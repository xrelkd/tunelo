{
  name,
  version,
  lib,
  nfpm,
  tunelo-static,
  pkgs,
  stdenv,
  packager ? "deb",
  arch ? "amd64",
}:

let
  nfpmConfig = pkgs.replaceVars ./nfpm.yaml {
    NAME = name;
    VERSION = version;
    ARCH = arch;
  };
in
stdenv.mkDerivation {
  pname = "${name}-${packager}";
  inherit version;

  nativeBuildInputs = [ nfpm ];

  dontUnpack = true;
  dontConfigure = true;
  dontBuild = true;

  installPhase = ''
    runHook preInstall

    staging=$(mktemp -d)
    mkdir -p "$staging/usr/bin"
    mkdir -p "$staging/usr/share/bash-completion/completions"
    mkdir -p "$staging/usr/share/fish/vendor_completions.d"
    mkdir -p "$staging/usr/share/zsh/site-functions"
    mkdir -p "$staging/usr/share/doc/tunelo"

    for cmd in tunelo-server tunelo-checker; do
      cp "${tunelo-static}/bin/$cmd" "$staging/usr/bin/"
    done

    for f in ${tunelo-static}/share/bash-completion/completions/*; do
      base=$(basename "$f")
      case "$base" in
        *.bash) cp "$f" "$staging/usr/share/bash-completion/completions/" ;;
        *) cp "$f" "$staging/usr/share/bash-completion/completions/$base.bash" ;;
      esac
    done

    cp ${tunelo-static}/share/fish/vendor_completions.d/* "$staging/usr/share/fish/vendor_completions.d/"
    cp ${tunelo-static}/share/zsh/site-functions/* "$staging/usr/share/zsh/site-functions/"

    for doc in README.md LICENSE LICENSE-MIT LICENSE-APACHE; do
      cp "${tunelo-static}/share/doc/tunelo/$doc" "$staging/usr/share/doc/tunelo/"
    done

    mkdir -p $out
    cd "$staging"
    nfpm package -f ${nfpmConfig} --packager ${packager} --target "$out"

    runHook postInstall
  '';

  meta = with lib; {
    description = "Proxy server and client toolkit (statically linked, ${packager} package)";
    homepage = "https://github.com/xrelkd/tunelo";
    license = with licenses; [
      mit
      asl20
    ];
    platforms = platforms.linux;
    maintainers = with maintainers; [ xrelkd ];
  };
}
