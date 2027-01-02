{
  name,
  version,
  lib,
  rustPlatform,
  installShellFiles,
}:

rustPlatform.buildRustPackage {
  pname = name;
  inherit version;

  src = lib.cleanSource ./..;

  cargoLock = {
    lockFile = ../Cargo.lock;
  };

  nativeBuildInputs = [
    installShellFiles
  ];

  doCheck = false;

  postInstall = ''
    for cmd in tunelo-server tunelo-checker; do
      installShellCompletion --cmd $cmd \
        --bash <($out/bin/$cmd completions bash) \
        --fish <($out/bin/$cmd completions fish) \
        --zsh  <($out/bin/$cmd completions zsh)
    done

    install -Dm644 -t $out/share/doc/tunelo \
      LICENSE LICENSE-MIT LICENSE-APACHE README.md
  '';

  meta = with lib; {
    description = "Proxy server and client toolkit (statically linked)";
    homepage = "https://github.com/xrelkd/tunelo";
    license = with licenses; [
      mit
      asl20
    ];
    platforms = platforms.linux;
    maintainers = with maintainers; [ xrelkd ];
    mainProgram = "tunelo-server";
  };
}
