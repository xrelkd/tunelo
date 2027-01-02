{
  name,
  version,
  lib,
  stdenv,
  rustPlatform,
  installShellFiles,
  ffmpeg,
  curl,
  darwin,
  completions ? null,
}:

rustPlatform.buildRustPackage {
  pname = name;
  inherit version;

  src = lib.cleanSource ./..;

  cargoLock.lockFile = ../Cargo.lock;

  nativeBuildInputs = [
    installShellFiles
    ffmpeg
    curl
  ];

  buildInputs = lib.optionals stdenv.hostPlatform.isDarwin [
    darwin.apple_sdk.frameworks.Security
    darwin.apple_sdk.frameworks.SystemConfiguration
  ];

  postInstall =
    (
      if completions != null then
        ''
          mkdir -p $out/share
          cp -r --no-preserve=mode ${completions}/share/* $out/share/
        ''
      else
        ''
          for cmd in tunelo-server tunelo-checker; do
            installShellCompletion --cmd $cmd \
              --bash <($out/bin/$cmd completions bash) \
              --fish <($out/bin/$cmd completions fish) \
              --zsh  <($out/bin/$cmd completions zsh)
          done
        ''
    )
    + ''
      install -Dm644 -t $out/share/doc/tunelo \
        LICENSE LICENSE-MIT LICENSE-APACHE README.md
    '';

  meta = with lib; {
    description = "Proxy server that supports SOCKS4a, SOCKS5 and HTTP tunnel";
    homepage = "https://github.com/xrelkd/tunelo";
    license = with licenses; [
      mit
      asl20
    ];
    maintainers = with maintainers; [ xrelkd ];
    mainProgram = "tunelo-server";
    platforms = platforms.linux ++ platforms.darwin;
  };
}
