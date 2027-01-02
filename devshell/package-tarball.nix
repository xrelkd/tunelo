{
  name,
  version,
  tunelo-static,
  target ? "x86_64-unknown-linux-musl",
  runCommand,
}:

runCommand "${name}-${version}-${target}.tar.gz" { } ''
  mkdir stage
  cd stage

  cp -r ${tunelo-static}/bin .
  cp -r ${tunelo-static}/share .
  cp ${tunelo-static}/share/doc/tunelo/README.md .
  cp ${tunelo-static}/share/doc/tunelo/LICENSE .
  cp ${tunelo-static}/share/doc/tunelo/LICENSE-MIT .
  cp ${tunelo-static}/share/doc/tunelo/LICENSE-APACHE .

  chmod -R +w .

  mkdir -p $out
  tar -czvf $out/${name}-${version}-${target}.tar.gz \
      --owner=0 --group=0 --numeric-owner \
      bin share README.md LICENSE LICENSE-MIT LICENSE-APACHE
''
