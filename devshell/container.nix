{
  name,
  version,
  dockerTools,
  tunelo,
  bashInteractive,
  buildEnv,
  ...
}:

dockerTools.buildImage {
  inherit name;
  tag = "v${version}";

  copyToRoot = buildEnv {
    name = "image-root";
    paths = [
      tunelo
      bashInteractive
    ];
    pathsToLink = [
      "/bin"
      "/share/doc"
    ];
  };

  config = {
    Entrypoint = [
      "${tunelo}/bin/tunelo-server"
      "serve"
    ];
    ExposedPorts = {
      "1080/tcp" = { };
      "3128/tcp" = { };
    };
  };
}
