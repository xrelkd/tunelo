use std::{
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use tunelo_base::{HostAddress, Route};
use tunelo_client::ProxyClient;
use tunelo_integration_tests::{
    net::{connect_with_retry, http_get},
    proxy::{RunningProxyServer, http_endpoint, http_listener},
    service::RunningTestService,
};

fn has_ffmpeg_tools() -> bool {
    Command::new("ffmpeg").arg("-version").output().is_ok()
        && Command::new("ffprobe").arg("-version").output().is_ok()
}

fn make_temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tunelo-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn generate_tiny_hls(root: &Path) -> PathBuf {
    let hls_dir = root.join("hls");
    std::fs::create_dir_all(&hls_dir).expect("create hls dir");
    let playlist = hls_dir.join("index.m3u8");
    let seg_pattern = hls_dir.join("seg_%03d.ts");

    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=2:size=320x240:rate=15",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=2",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-g",
            "15",
            "-sc_threshold",
            "0",
            "-c:a",
            "aac",
            "-b:a",
            "64k",
            "-hls_time",
            "1",
            "-hls_playlist_type",
            "vod",
            "-hls_segment_filename",
            seg_pattern.to_str().expect("seg path"),
            playlist.to_str().expect("playlist path"),
        ])
        .status()
        .expect("run ffmpeg");
    assert!(status.success(), "ffmpeg must generate HLS");
    hls_dir
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn proxies_hls_playlist_and_segments_when_ffmpeg_available() {
    if !has_ffmpeg_tools() {
        eprintln!("skipping streaming test: ffmpeg/ffprobe not found in PATH");
        return;
    }

    let temp = make_temp_dir("hls");
    let hls_dir = generate_tiny_hls(&temp);

    // Serve generated HLS files via the test HTTP service.
    let http = RunningTestService::spawn_http(Some(temp.clone())).await;
    let (proxy, proxy_port) =
        RunningProxyServer::start_direct_with_retry("hls-proxy", http_listener);

    let client = ProxyClient::builder()
        .connect_timeout(Duration::from_secs(5))
        .build(Route::single(http_endpoint(proxy_port)));

    // Fetch playlist through proxy.
    let mut stream = connect_with_retry(&client, &HostAddress::from(http.addr)).await;
    let playlist_resp = http_get(&mut stream, &http.addr.to_string(), "/hls/index.m3u8").await;
    assert_eq!(playlist_resp.status_code, 200);
    let playlist_text = String::from_utf8(playlist_resp.body).expect("playlist utf8");
    assert!(playlist_text.contains("#EXTM3U"));

    let segment_names: Vec<String> = playlist_text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(ToOwned::to_owned)
        .collect();
    assert!(!segment_names.is_empty(), "playlist should contain segments");

    // Fetch each segment through proxy and validate TS sync byte.
    let mut merged = Vec::new();
    for seg in &segment_names {
        let mut s = connect_with_retry(&client, &HostAddress::from(http.addr)).await;
        let resp = http_get(&mut s, &http.addr.to_string(), &format!("/hls/{seg}")).await;
        assert_eq!(resp.status_code, 200, "segment {seg} should be served");
        assert!(!resp.body.is_empty(), "segment {seg} should not be empty");
        assert_eq!(resp.body[0], 0x47, "segment {seg} should start with MPEG-TS sync byte");
        merged.extend_from_slice(&resp.body);
    }

    // Optional sanity check: merged TS is readable by ffprobe when available.
    let merged_path = hls_dir.join("merged.ts");
    std::fs::write(&merged_path, &merged).expect("write merged ts");
    let probe = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_format",
            "-show_streams",
            merged_path.to_str().expect("merged path"),
        ])
        .output()
        .expect("run ffprobe");
    assert!(
        probe.status.success(),
        "ffprobe should read merged TS: {}",
        String::from_utf8_lossy(&probe.stderr)
    );

    proxy.shutdown().await;
    http.shutdown().await;

    drop(std::fs::remove_dir_all(&temp));
}
