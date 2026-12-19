<div align="center">
  <p><i>All glory and honor to God יהוה in the name of Yeshua the Messiah (Jesus Christ).</i></p>
</div>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/hero-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/hero-light.svg">
    <img src="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/hero-dark-static.webp" alt="Rullst: aplicações seguras em Rust, com tudo o que um produto precisa já incluído." width="100%">
  </picture>
</p>

<h1 align="center">🌐🦀📜 Rullst 📜🦀🌐</h1>

<p align="center">
  <b>Um framework web para Rust que já vem com tudo:</b> páginas renderizadas no servidor, ORM, login, filas, e-mail, cobrança e painel de administração,<br>
  com cabeçalhos de segurança e proteção CSRF ligados desde a primeira requisição e um WAF em produção. Feito sobre Axum, Tokio e SQLx.
</p>

<p align="center">
  <a href="https://crates.io/crates/rullst"><img src="https://img.shields.io/crates/v/rullst?style=for-the-badge&color=10b981&logo=rust" alt="Crates.io"></a>
  <a href="https://docs.rs/rullst"><img src="https://img.shields.io/docsrs/rullst?style=for-the-badge&logo=docsdotrs" alt="Docs.rs"></a>
  <img src="https://img.shields.io/badge/License-MIT-yellow.svg?style=for-the-badge" alt="Licença: MIT">
</p>

<p align="center">
  <a href="#comece"><strong>Comece em 30 segundos</strong></a> ·
  <a href="#por-que"><strong>Por que Rullst</strong></a> ·
  <a href="https://rullst.github.io/Rullst/book/pt-BR/index.html"><strong>Primeira hora em português</strong></a> ·
  <a href="https://academy.rullst.win/pt-BR"><strong>Rullst Academy</strong></a> ·
  <a href="https://discord.com/invite/2ntKFtsSjw"><strong>Discord</strong></a> ·
  <a href="README.md"><strong>English</strong></a>
</p>

<a id="por-que"></a>

## 🧭 Por que Rullst

O Rust oferece ótimas peças; o Rullst monta essas peças para você. Um único
comando cria um projeto que já nasce com as proteções de segurança, os testes e
o CI no lugar, e o que um produto precisa (dados, login, filas, e-mail,
cobrança, administração) vem de um conjunto de pacotes coordenados e com versão
única. Continua sendo Rust comum sobre o Axum: um `axum::Router` também funciona
dentro dele.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/pipeline-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/pipeline-light.svg">
    <img src="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/pipeline-dark.svg" alt="O caminho de uma requisição num projeto novo do Rullst: cabeçalhos de segurança com um nonce de CSP por requisição, depois o WAF (que recusa requisições suspeitas em staging e produção e só registra em desenvolvimento), depois a proteção CSRF e, por fim, o seu código. Todo projeto gerado também tem um teste de cada página, testes de segurança e um CI com Clippy, testes, cargo audit e busca de segredos." width="100%">
  </picture>
</p>

Em palavras simples:

- 🛡️ **Protegido desde o primeiro dia:** envios de formulário forjados são
  recusados, o navegador recebe cabeçalhos de segurança e, com o site no ar, um
  filtro bloqueia padrões comuns de ataque. Em desenvolvimento esse filtro só
  registra o que veria.
- 💳 **O que um produto precisa, pronto:** pagamentos (Stripe, e Pix e cartão
  pela InfinitePay), painel de administração (Nexus), e-mail, filas e login com
  senha, passkeys ou contas Google e GitHub.
- 🦀 **Tudo em Rust:** as páginas são montadas no servidor com htmx, sem um
  projeto JavaScript separado para manter.
- 🧩 **Erros de página pegos na compilação, antes do deploy:** uma variável ou
  campo com nome errado, um valor do tipo errado ou uma tag que não fecha viram
  erro de compilação, e não uma página quebrada que um usuário encontra depois,
  porque o HTML é escrito dentro do código Rust com a macro `html!`. À parte
  disso, todo valor inserido passa por escape, como na maioria dos motores de
  template: um comentário com `<script>` aparece como texto em vez de rodar no
  navegador de outros visitantes (XSS). Não há arquivos de template lidos em
  tempo de execução nem passo com Node.js ou npm; uma página é uma função Rust
  comum. O custo: uma sintaxe parecida com HTML, mas não idêntica (alguns
  textos vão entre aspas), uma recompilação a cada mudança (o
  `cargo rullst dev` recompila ao salvar) e, para quem só mexe em HTML e CSS,
  arquivos Rust para editar.
- 🔓 **Sem amarras:** a `html!` é o padrão dos projetos gerados, não uma
  obrigação. Uma rota pode devolver HTML do Tera ou do MiniJinja (arquivos de
  template que um designer pode editar), do Askama ou do Maud, ou o starter API
  pode servir JSON para um frontend React, Vue ou Svelte.
- 🧪 **Testes desde o primeiro commit:** cada projeto novo vem com um teste de
  cada página e um CI pronto.

O que pesar antes de escolher: o Rullst tem um único mantenedor, uma comunidade
pequena e nenhuma auditoria de segurança externa. Compare com Loco, Topcoat e
Laravel for Rust na página [Rullst comparado](https://rullst.win/pt-br/comparar/),
que mostra também quando cada um é a melhor escolha.

<a id="comece"></a>

## ⚡ Comece em 30 segundos

Com o Rust instalado ([rustup.rs](https://rustup.rs/)):

```bash
cargo install cargo-rullst --version =13.1.0-rc.1 --locked
cargo rullst new my_app    # choose the Blank, API or SaaS starter
cd my_app
cargo rullst dev           # rebuilds and restarts every time you save
```

O `cargo rullst new` pergunta qual modelo usar (Blank, API ou SaaS), e o
`cargo rullst dev` recompila e reinicia o app sempre que você salva.

A versão vem escrita porque a 13.1 ainda é uma *release candidate* (uma prévia
da próxima versão), e é ela que traz as correções de segurança de 17 de dezembro
de 2026. A primeira compilação leva alguns minutos; as seguintes são bem mais
rápidas. Travou? `cargo rullst doctor` confere sua instalação e o projeto.

Próximos passos: [primeira hora em português](https://rullst.github.io/Rullst/book/pt-BR/index.html)
· [documentação completa (em inglês)](https://rullst.github.io/Rullst/book/)
· [exemplos para copiar](https://github.com/Rullst/Rullst/tree/main/examples)

## 🌍 Feito com Rullst

Sites no ar hoje, todos feitos com Rullst:

- [Rullst Academy](https://academy.rullst.win/pt-BR): curso gratuito de Rust e Rullst.
- [Capoeira Vene](https://capoeira.vene.win/): site de uma escola de capoeira, com login e pagamentos.
- [Tio Vené](https://vene.win/): aulas particulares de tecnologia.
- [SaaS em produção](https://saas.rullst.win/): com compras reais pelo Stripe.
- Demonstrações: [Showcase](https://rullst-showcase.redpond-24d9228d.eastus.azurecontainerapps.io/),
  [LMS](https://rullst-lms.redpond-24d9228d.eastus.azurecontainerapps.io/) e
  [Portfolio](https://rullst-portfolio.redpond-24d9228d.eastus.azurecontainerapps.io/)
  (dormem quando ninguém acessa; o primeiro carregamento pode levar 20–30 segundos).

## 🎓 Aprenda na Rullst Academy

A [Rullst Academy](https://academy.rullst.win/pt-BR) ensina Rust e Rullst do zero
até colocar um site no ar, de graça, para quem tem 13 anos ou mais. As lições são
curtas, em português e em inglês, e cada trilha termina com um projeto que fica
com você.

## 🤝 Participe

Experimente um modelo, conte o que travou, melhore um tutorial ou envie uma
correção com testes. Dúvidas e conversa no
[Discord](https://discord.com/invite/2ntKFtsSjw); problemas em
[issues](https://github.com/Rullst/Rullst/issues/new/choose) (em português ou
inglês). Falhas de segurança são comunicadas em particular, como explica o
[`SECURITY.md`](https://github.com/Rullst/Rullst/blob/main/SECURITY.md), nunca
numa issue pública.

O Rullst é mantido por uma pessoa. Se ele te ajuda, você pode apoiar pelo
[GitHub Sponsors](https://github.com/sponsors/Rullst).

[Licença MIT](https://github.com/Rullst/Rullst/blob/main/LICENSE)
· [README completo em inglês](README.md)

<div align="center">
  <p><i>All glory and honor to God יהוה in the name of Yeshua the Messiah (Jesus Christ).</i></p>
</div>
