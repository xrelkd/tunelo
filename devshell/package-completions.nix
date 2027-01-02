{
  runCommand,
  installShellFiles,
  tunelo,
}:

runCommand "tunelo-completions" { nativeBuildInputs = [ installShellFiles ]; } ''
  mkdir -p $out/share
  for cmd in tunelo-server tunelo-checker; do
    installShellCompletion --cmd $cmd \
      --bash <(${tunelo}/bin/$cmd completions bash) \
      --fish <(${tunelo}/bin/$cmd completions fish) \
      --zsh  <(${tunelo}/bin/$cmd completions zsh)
  done
''
