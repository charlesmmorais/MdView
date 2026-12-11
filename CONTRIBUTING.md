# Contribuindo com o MdView

Obrigado pelo interesse!

1. Abra uma [issue](https://github.com/charlesmmorais/MdView/issues) descrevendo o bug ou a ideia antes de mudanças grandes.
2. Faça um fork e crie um branch a partir de `main`.
3. Antes de abrir o pull request, rode:

   ```powershell
   cargo fmt --all
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

4. Registre a mudança na seção **[Não lançado]** do [CHANGELOG](CHANGELOG.md).

Princípios do projeto: **simples, eficiente e elegante**. Prefira poucas dependências, binário pequeno e nenhuma configuração obrigatória.
