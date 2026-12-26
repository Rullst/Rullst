//! The Brazilian Portuguese comparison page (`/pt-br/comparar/`).

use rullst::html;
use rullst::html::Markup;

use super::pt_topics;
use crate::pages::blocks;
use crate::pages::{Context, Lang, made_with};

/// The Brazilian Portuguese comparison page (`/pt-br/comparar/`).
pub fn page(cx: &Context, summary: Option<Markup>, results: Markup) -> Markup {
    html! {
        <!doctype html>
        <html lang="pt-BR">
            <head>
                <meta charset="utf-8" />
                <meta name="viewport" content="width=device-width, initial-scale=1" />
                <meta name="referrer" content="no-referrer" />
                <meta name="description" content="Rullst, Loco, Topcoat e Laravel for Rust lado a lado: renderização, dados, autenticação, jobs, e-mail, cobrança, admin, CLI, deploy, estabilidade e maturidade, com a versão em que cada fato foi verificado." />
                <meta http-equiv="Content-Security-Policy" content="default-src 'self'; style-src 'self'; script-src 'none'; img-src 'self'; connect-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'" />
                <meta property="og:title" content="Rullst, Loco, Topcoat e Laravel for Rust comparados" />
                <meta property="og:url" content="https://rullst.win/pt-br/comparar/" />
                <meta property="og:locale" content="pt_BR" />
                <meta property="og:locale:alternate" content="en_US" />
                <title>"Rullst, Loco, Topcoat e Laravel for Rust comparados — Rullst"</title>
                {blocks::head_links("https://rullst.win/pt-br/comparar/", "https://rullst.win/compare/", "https://rullst.win/pt-br/comparar/", &cx.assets.css)}
            </head>
            <body>
                {blocks::static_nav(Lang::PtBr, "/compare/", "/pt-br/comparar/", "/pt-br/#performance")}
                <main id="main" class="shell section compare-page">
                    <p class="eyebrow"><span class="short-line" aria-hidden="true"></span>" Quatro frameworks web em Rust. Fatos verificados."</p>
                    <h1>"Rullst, Loco, Topcoat e Laravel for Rust,"<br /><span class="accent-green">"o que cada um escolheu e quanto isso custa."</span></h1>
                    <section id="in-one-minute" class="compare-minute" aria-labelledby="in-one-minute-heading">
                        <h2 id="in-one-minute-heading">"Em um minuto"</h2>
                        <ol>
                            <li>"Loco, Topcoat, Laravel for Rust e Rullst servem para construir sites e serviços web em Rust. A diferença está no que já vem pronto no primeiro dia e em quão maduro cada um é."</li>
                            <li>"Todo projeto novo do Rullst começa com as proteções ligadas: envios de formulário forjados são recusados, o navegador recebe cabeçalhos de segurança e, com o site no ar, um filtro bloqueia padrões comuns de ataque. Nenhum dos outros três documenta um filtro assim."</li>
                            <li>"O Rullst também traz pagamentos (Stripe, e Pix e cartão de crédito pela InfinitePay), uma tela de admin para a equipe editar dados, envio de e-mail e jobs em segundo plano. As páginas são montadas no servidor, em Rust, sem um projeto JavaScript separado para manter."</li>
                            <li>"O que pesar: um único mantenedor, uma comunidade pequena, nenhuma auditoria externa, e dez alertas de segurança de 17 de dezembro de 2026, corrigidos na 13.1.0. As proteções custam um pouco de velocidade em cada requisição."</li>
                            <li>"Loco: versão 1.x estável e a maior comunidade. Topcoat: interatividade do navegador escrita em Rust; inicial e experimental, segundo o próprio README. Laravel for Rust: as convenções do Laravel, da equipe do Laravel; beta, e o frontend padrão precisa de Node.js."</li>
                        </ol>
                    </section>
                    <p class="compare-lede">"Os quatro constroem aplicações web em Rust sobre o "<a href="#term-tokio">"Tokio"</a>", e cada um é a melhor escolha para alguns projetos. Em cada tema, esta página diz em palavras simples o que ele é e depois o que cada framework escolheu, a vantagem dessa escolha e o custo dela. A escolha vem da documentação de cada projeto; quando um projeto não documenta algo, a página diz isso em vez de adivinhar. A vantagem e o custo são a leitura de quem escreve a página sobre essa escolha, não uma medição."</p>
                    <p class="compare-checked" id="checked">"Verificado em "<time datetime="2026-12-17">"17 de dezembro de 2026"</time>" com Rullst "<code>"rullst 13.1.0-rc.1"</code>", Loco "<code>"loco-rs 1.4.0"</code>", Topcoat "<code>"topcoat 0.12.1"</code>" e Laravel for Rust "<code>"laravel-rust 0.4.0"</code>", a versão mais recente de cada um nesse dia; o que a página diz sobre a versão do próprio Rullst foi atualizado em 26 de dezembro de 2026 para a 13.1.0. O Laravel for Rust é um framework 0.x, publicado pela primeira vez em 29 de novembro de 2026; o que esta página diz sobre ele vem da documentação, do README e do código-fonte dele na tag 0.4.0. Quem escreveu esta página é o mantenedor do Rullst. Se algum fato estiver errado ou desatualizado, "<a href="https://github.com/Rullst/Rullst/issues">"abra uma issue"</a>"."</p>
                    <ul class="compare-jump" aria-label="Temas">
                        <li><a href="#fit">"Quando cada um faz sentido"</a></li><li><a href="#glance-caption">"Visão geral"</a></li><li><a href="#topic-rendering">"Renderização"</a></li><li><a href="#topic-database">"Banco de dados"</a></li><li><a href="#topic-security">"Segurança"</a></li><li><a href="#topic-jobs">"Jobs"</a></li><li><a href="#topic-mail">"E-mail"</a></li><li><a href="#topic-billing">"Pagamentos"</a></li><li><a href="#topic-admin">"Admin"</a></li><li><a href="#topic-cli">"CLI"</a></li><li><a href="#topic-deployment">"Deploy"</a></li><li><a href="#topic-stability">"Estabilidade"</a></li><li><a href="#topic-maturity">"Comunidade"</a></li><li><a href="#benchmarks">"Desempenho"</a></li><li><a href="#not-covered">"Fora desta página"</a></li><li><a href="#ui-frameworks">"Leptos e Dioxus"</a></li><li><a href="#glossary">"Glossário"</a></li>
                    </ul>
                    <section id="fit" aria-labelledby="fit-heading">
                        <h2 id="fit-heading">"Quando cada um faz sentido"</h2>
                        <p>"Os cartões dizem quando cada framework é a melhor escolha, e a tabela depois deles resume o que os temas abaixo documentam. Não documentado quer dizer que a documentação do projeto não descreve aquilo; você ainda pode implementá-lo por conta própria. Os termos com link na tabela levam à explicação simples deles no "<a href="#glossary">"glossário"</a>"."</p>
                        <ul class="compare-fit">
                            <li>
                                <h3>"Escolha o Rullst quando"</h3>
                                <ul>
                                    <li>"você quer proteção contra CSRF e cabeçalhos seguros ligados desde o primeiro commit, um WAF que bloqueia requisições suspeitas em staging e produção, e um teste gerado que os verifica;"</li>
                                    <li>"você cobra clientes pelo Stripe (webhooks assinados e proteção contra repetição) ou por Pix e cartão de crédito pela InfinitePay (cada pagamento confirmado com a InfinitePay);"</li>
                                    <li>"a equipe precisa de um admin sobre os dados da sua aplicação (Nexus);"</li>
                                    <li>"você quer SQLite, PostgreSQL ou MySQL/MariaDB, e e-mail por Resend, SMTP, SendPulse ou AWS SES (o último testado só offline);"</li>
                                    <li>"você prefere ficar em Rust sem manter um build de cliente separado com Node.js e npm: páginas "<a href="#term-html"><code>"html!"</code></a>" renderizadas no servidor (com escape por padrão para ajudar a evitar injeção de script), com htmx e a build CSP do Alpine.js já ligados."</li>
                                </ul>
                                <p>"Leve em conta: o Rullst 13.0.0 foi publicado em dezembro de 2026 (o projeto em si, em maio de 2026) pelo seu único mantenedor, não passou por auditoria externa, dez "<a href="https://github.com/Rullst/Rullst/security/advisories">"alertas de segurança"</a>" publicados em 17 de dezembro de 2026 o afetam e estão corrigidos na 13.1.0, e toda requisição paga por essas camadas de segurança (veja "<a href="#benchmarks">"Desempenho"</a>")."</p>
                            </li>
                            <li>
                                <h3>"Escolha o Loco quando"</h3>
                                <ul>
                                    <li>"você precisa de uma versão 1.x estável hoje;"</li>
                                    <li>"você quer convenções no estilo Rails e geradores de modelos, scaffolds, workers e arquivos de deploy;"</li>
                                    <li>"você prefere o Sea-ORM, ou autenticação por JWT para clientes de API;"</li>
                                    <li>"você quer filas de jobs também no PostgreSQL, além de Redis ou SQLite, e a maior comunidade dos quatro."</li>
                                </ul>
                                <p>"Leve em conta: pagamentos e uma interface de admin não fazem parte da documentação dele, os cabeçalhos de segurança ficam desligados até você ligá-los, e a proteção contra CSRF só vem ligada no starter com renderização no servidor."</p>
                            </li>
                            <li>
                                <h3>"Escolha o Topcoat quando"</h3>
                                <ul>
                                    <li>"você quer comportamento no navegador escrito em Rust: as expressões "<code>"$(...)"</code>" dele rodam no navegador como JavaScript gerado, sem bundle "<a href="#term-wasm">"Wasm"</a>" e sem etapa de build no cliente;"</li>
                                    <li>"você quer cookies de sessão rigorosos e uma checagem de origem ligada por padrão, ou geração de OpenAPI para a sua API;"</li>
                                    <li>"você quer um framework pequeno, mantido na organização tokio-rs."</li>
                                </ul>
                                <p>"Leve em conta: o README o descreve como em estágio inicial e experimental; autenticação e jobs em segundo plano estão no roadmap dele, assim como a documentação de deploy."</p>
                            </li>
                            <li>
                                <h3>"Escolha o Laravel for Rust quando"</h3>
                                <ul>
                                    <li>"você conhece as convenções do Laravel e as quer em Rust: guards e policies, mailables, filas, notificações e broadcasting, com modelos verificados em tempo de compilação;"</li>
                                    <li>"você quer uma interface Inertia em React, Vue ou Svelte sem escrever uma API JSON separada;"</li>
                                    <li>"você quer filas num banco de dados, no Redis, no Amazon SQS ou num serviço gerenciado, com agendador e workflows duráveis;"</li>
                                    <li>"você quer uma hospedagem gerenciada da mesma equipe (Laravel Cloud)."</li>
                                </ul>
                                <p>"Leve em conta: a documentação dele o chama de beta, e ele está no crates.io desde 29 de novembro de 2026; o frontend padrão exige Node.js; SMTP, pagamentos e uma interface de admin não fazem parte da documentação dele, e você escreve as páginas de login (um starter kit que as tem está fixado na 0.1)."</p>
                            </li>
                        </ul>
                        <p class="compare-glance-caption" id="glance-caption">"Visão geral: o que cada framework documenta, verificado em 17 de dezembro de 2026."</p>
                        <div class="compare-glance" role="region" aria-labelledby="glance-caption" tabindex="0">
                            <table aria-labelledby="glance-caption">
                                <thead><tr><th scope="col">"Você precisa de"</th><th scope="col">"Rullst"</th><th scope="col">"Loco"</th><th scope="col">"Topcoat"</th><th scope="col">"Laravel for Rust"</th></tr></thead>
                                <tbody>
                                    <tr><th scope="row">"Proteção contra "<a href="#term-csrf">"CSRF"</a></th><td>"Ligada em todo starter gerado"</td><td>"Desligada por padrão; ligada no starter com renderização no servidor desde a 1.4.0"</td><td>"Uma checagem de origem, ligada por padrão; tokens CSRF não são documentados"</td><td>"Ligada por padrão nas rotas do navegador: uma checagem de origem, senão um token da sessão"</td></tr>
                                    <tr><th scope="row"><a href="#term-headers">"Cabeçalhos de segurança"</a></th><td>"Ligados em todo starter gerado"</td><td>"Disponíveis, desligados por padrão"</td><td>"Não documentados"</td><td>"Dois ligados por padrão ("<code>"X-Frame-Options"</code>", "<code>"X-Content-Type-Options"</code>")"</td></tr>
                                    <tr><th scope="row">"Filtro de requisições hostis ("<a href="#term-waf">"WAF"</a>")"</th><td>"Ligado: recusa requisições suspeitas em staging e produção, só as registra em desenvolvimento e não roda nos testes"</td><td>"Não documentado"</td><td>"Não documentado"</td><td>"Não documentado"</td></tr>
                                    <tr><th scope="row">"Contas de usuário e senhas"</th><td>"Argon2 e "<a href="#term-session">"sessões"</a>" criptografadas; passkeys e OAuth2/OIDC opcionais"</td><td><a href="#term-jwt">"JWT"</a>" e Argon2id; todo app gerado com banco de dados tem cadastro, login, verificação de e-mail, redefinição de senha e magic links (como endpoints de API); sessões e OAuth2 opcionais"</td><td>"Sessões com armazenamento que você fornece; autenticação está no roadmap dele, hash de senha não é documentado"</td><td>"Sessões e bcrypt, redefinição de senha, verificação de e-mail; login social com Google, GitHub e Microsoft; você escreve as páginas de login (um starter kit fixado na 0.1 as tem)"</td></tr>
                                    <tr><th scope="row">"Pagamentos e seus webhooks"</th><td>"Stripe (webhooks assinados, proteção contra repetição) e InfinitePay para Pix e cartão de crédito (cada notificação confirmada com a InfinitePay)"</td><td>"Não documentados; um extractor de webhooks assinados desde a 1.4.0"</td><td>"Não documentados"</td><td>"Não documentados"</td></tr>
                                    <tr><th scope="row">"Admin para os seus dados"</th><td>"Gerado para os modelos que você registra (Nexus)"</td><td>"Não documentado"</td><td>"Não incluído (existe um app de demonstração de admin)"</td><td>"Não documentado"</td></tr>
                                    <tr><th scope="row">"Jobs em segundo plano"</th><td><a href="#term-queue">"Filas"</a>" em processo, SQLite ou Redis e um "<a href="#term-scheduler">"agendador cron"</a>"; novas tentativas e filas de mensagens mortas no rullst-messaging"</td><td>"Em processo, Redis, PostgreSQL ou SQLite, com agendador"</td><td>"No roadmap dele"</td><td>"Banco de dados, Redis, Amazon SQS ou filas do Laravel Cloud, com agendador e workflows duráveis"</td></tr>
                                    <tr><th scope="row">"Serviços de e-mail"</th><td>"Resend, AWS SES, SendPulse, SMTP (AWS SES testado só offline)"</td><td>"SMTP"</td><td>"SMTP"</td><td>"Resend, Amazon SES (nenhum transporte SMTP incluído)"</td></tr>
                                    <tr><th scope="row">"Bancos de dados"</th><td>"SQLite, PostgreSQL, MySQL/MariaDB"</td><td>"SQLite, PostgreSQL"</td><td>"SQLite, pelo Toasty (o próprio Toasty também suporta PostgreSQL, MySQL e DynamoDB)"</td><td>"PostgreSQL, MySQL/MariaDB, SQLite"</td></tr>
                                    <tr><th scope="row">"Comportamento no navegador escrito em Rust"</th><td>"Não: "<a href="#term-htmx">"htmx e Alpine.js"</a></td><td>"Não: "<a href="#term-template">"templates"</a>" Tera, ou uma "<a href="#term-spa">"SPA"</a>" em React"</td><td>"Sim: expressões "<code>"$(...)"</code>" viram JavaScript"</td><td>"Não: "<a href="#term-inertia">"Inertia"</a>" com React (ou Vue ou Svelte), ou templates Jinja"</td></tr>
                                    <tr><th scope="row">"Atualizações em tempo real"</th><td><a href="#term-sse">"Server-sent events"</a>" e WebSockets; os broadcasts ficam dentro de um processo"</td><td>"Turbo Streams por server-sent events dentro de um processo (desde a 1.4.0); nenhuma camada de WebSocket incluída"</td><td>"Regiões de página "<code>"live!"</code>", atualizadas pela resposta ou por um WebSocket; rotas de server-sent events e de WebSocket; Datastar por server-sent events"</td><td>"WebSockets pelo Reverb: um servidor local para desenvolvimento, o Reverb gerenciado do Laravel Cloud em produção"</td></tr>
                                    <tr><th scope="row">"Versão estável"</th><td>"Sim: 13.1.0 desde 26 de dezembro de 2026, depois de dois "<a href="#term-rc">"release candidates"</a>" (prévias publicadas para testes antes da versão final); tem as correções dos dez alertas de segurança de 17 de dezembro de 2026, que afetam a 13.0.0"</td><td>"Sim: 1.x desde julho de 2026"</td><td>"Não: 0.x, que o README dele chama de experimental"</td><td>"Não: 0.x, que a documentação dele chama de beta"</td></tr>
                                    <tr><th scope="row">"Comunidade"</th><td>"A menor dos quatro; um mantenedor"</td><td>"A maior dos quatro"</td><td>"Em crescimento, na organização tokio-rs"</td><td>"Nova: 0.x desde 29 de novembro de 2026, da organização Laravel"</td></tr>
                                </tbody>
                            </table>
                        </div>
                    </section>
                    {pt_topics::topics()}
                    <section id="benchmarks" aria-labelledby="benchmarks-heading">
                        <h2 id="benchmarks-heading">"Desempenho"</h2>
                        {summary}
                        <p>"Estes números não são escritos à mão. O benchmark mede cada nova versão do Rullst uma vez, e cada build diário deste site insere os resultados mais recentes da suíte "<a href="/Benchmarks/">"Rullst/Benchmarks"</a>" para os quatro frameworks, o Actix Web, o Gin e os frameworks de outras linguagens que ele mede (Phoenix, ASP.NET Core, Spring Boot, Ruby on Rails, Laravel, Django, FastAPI, NestJS e Fastify), além de uma configuração mínima do Rullst. O mantenedor do Rullst também mantém esse benchmark e escreveu todas as implementações dele, na configuração de produção documentada de cada framework; leia cada pontuação com isso em mente. A página de resultados dele diz se estes resultados passam pela porta de publicação do próprio benchmark. Os resultados abaixo dão a data da rodada e, em cada linha, a versão que ela mediu, que pode ser mais antiga que as versões com que os temas acima foram verificados; a próxima rodada mede as versões mais novas."</p>
                        <div class="benchmark-howto">
                            <h3>"Como ler estes números"</h3>
                            <ul>
                                <li><strong>"1,00× é o Axum."</strong>" Cada pontuação divide o resultado de um framework pelo resultado do "<a href="#term-axum">"Axum"</a>", um framework Rust pequeno usado como referência, medido na mesma máquina em rodadas alternadas. 0,50× é metade do resultado do Axum e 2,00× é o dobro. Mais é melhor em todas as pontuações: em memória e tempo de inicialização a razão é invertida, então uma pontuação maior significa menos RAM ou uma inicialização mais rápida. O Axum é um motor Rust mínimo e muito rápido, sem ORM, sem sessões e sem camadas de segurança."</li>
                                <li><strong>"Empates e ±."</strong>" As máquinas são máquinas de nuvem compartilhadas, então os resultados variam de uma execução para outra. \"±6%\" ao lado de uma pontuação é a margem de empate: duas pontuações mais próximas que isso são dadas como empatadas, porque esta rodada não consegue mostrar que a diferença é real (nem mostra que elas são iguais). Pontuações tão próximas dividem um intervalo de posições, como \"3–7\": essas implementações estão nas posições 3 a 7, sem ordem entre elas."</li>
                                <li><strong>"As categorias respondem a perguntas diferentes."</strong>" Hello world: quanto um framework custa por requisição quando a página é trivial. Banco de dados: como ele lê, grava e renderiza linhas. Aplicação: como ele trata requisições pequenas no formato das de uma aplicação (entrada no caminho ou na query, validação de JSON ou de formulário, uma gravação, um formulário com proteção contra CSRF, um usuário autenticado). Memória: quanta RAM ele precisa sob carga. Inicialização: quão rápido ele inicia. Estabilidade (passou ou falhou): se ele continua funcionando sob carga mais pesada."</li>
                                <li><strong>"Uma nota sobre bancos de dados."</strong>" Hello world mostra o custo próprio de um framework por requisição, que importa quando um servidor atende muitas requisições; Banco de dados e Aplicação somam a leitura, a gravação e as checagens que a maioria das páginas também faz. Leia as categorias em conjunto. O quanto o banco de dados, e não o framework, dita o ritmo de uma aplicação depende das consultas dela e de onde o banco roda, o que este benchmark não mede."</li>
                                <li><strong>"A pontuação geral é um resumo."</strong>" Ela combina as cinco pontuações de categoria, com Hello world, Banco de dados e Aplicação contados duas vezes e Memória e Inicialização uma vez, para uma leitura rápida. As categorias são o resultado de verdade: outros pesos mudam a ordem, como mostram os resultados completos."</li>
                                <li><strong>"O Rullst aparece duas vezes."</strong>" \"Rullst\" é a aplicação que o "<code>"cargo rullst new"</code>" gera, com a pilha de produção do "<code>"Server"</code>" ligada: o WAF, a proteção contra CSRF, os cookies seguros e os cabeçalhos seguros (o log de acesso dele, também ligado por padrão, fica desligado no benchmark, como o log por requisição de todas as implementações); é o Rullst com posição. \"Rullst (mínimo)\" usa o mesmo roteador, o mesmo ORM e os mesmos templates "<code>"html!"</code>", servidos pelo próprio servidor do Axum, sem o "<code>"Server"</code>", como o app do Axum; é um diagnóstico, com pontuações e sem posição. As duas são a mesma aplicação, exceto pelo "<code>"Server"</code>" e pelo middleware que ele adiciona, então a diferença entre as duas linhas é o que essa pilha, incluindo o próprio "<code>"Server"</code>", custou nos servidores do benchmark; como ela se divide entre as partes não foi medido, e onde o \"Rullst (mínimo)\" também fica atrás do Axum, a pilha não explica a diferença inteira."</li>
                                <li><strong>"Os pools de banco de dados são diferentes."</strong>" Desde a 13.0.0-rc.1, o pool do Rullst faz um ping numa conexão PostgreSQL antes de entregá-la só quando ela ficou ociosa por pelo menos 500 ms. O Axum de referência, o Actix Web e o Loco fazem o ping a cada aquisição (o padrão do SQLx, que o SeaORM 2.0.4 usado pelo Loco mantém). A documentação do Laravel for Rust dá o tamanho e os tempos limite do pool, mas não diz se ele verifica uma conexão antes de entregá-la. Cada pontuação de Banco de dados e de Aplicação inclui a configuração do pool; os resultados completos dão as pontuações do Axum com o ping desligado ("<a href="/Benchmarks/diagnostics/#pool">"padrões da camada de banco de dados"</a>", em inglês)."</li>
                            </ul>
                        </div>
                        <div class="benchmark-results" data-benchmark-results>
                            {results}
                        </div>
                    </section>
                    <section id="not-covered" aria-labelledby="not-covered-heading">
                        <h2 id="not-covered-heading">"O que esta página deixa de fora"</h2>
                        <p>"Os onze temas e a tabela deixam de fora recursos que alguns dos frameworks documentam nessas versões. O Laravel for Rust documenta um cache, busca de texto completo, feature flags, armazenamento de arquivos compatível com S3, limite de requisições em geral e failover de e-mail; o Loco documenta armazenamento em S3, Azure e Google Cloud, um cache e, desde a 1.4.0, um "<code>"OutboundGuard"</code>" que recusa requisições de saída para endereços privados; o Topcoat documenta localização com arquivos de tradução Fluent, server functions que o navegador pode chamar e Tailwind CSS sem Node.js. Os outros pacotes do Rullst (IA, IoT, privacidade, labs e supervisão) estão na página inicial."</p>
                    </section>
                    <section id="ui-frameworks" aria-labelledby="ui-frameworks-heading">
                        <h2 id="ui-frameworks-heading">"Por que não Leptos ou Dioxus?"</h2>
                        <p class="compare-checked" id="checked-ui">"Verificado em "<time datetime="2026-11-27">"27 de novembro de 2026"</time>" com Leptos "<code>"leptos 0.8.23"</code>" e Dioxus "<code>"dioxus 0.7.10"</code>", as versões estáveis mais recentes de cada um nesse dia."</p>
                        <p>"Leptos e Dioxus são full-stack em outro sentido: são frameworks de interface. Os mesmos componentes Rust podem renderizar HTML no servidor e depois rodar no navegador como WebAssembly, que hidrata esse HTML, e as server functions permitem que o navegador chame código Rust que roda só no servidor. O Dioxus também tem como alvo desktop e dispositivos móveis."</p>
                        <p>"Por serem frameworks de interface, nenhum dos dois traz ORM, migrações ou autenticação, e nenhum documenta e-mail, jobs em segundo plano ou painel de admin. O livro do Leptos diz que o próprio Leptos não fornece nem o servidor HTTP nem o banco de dados; a documentação do Dioxus diz que ele não oferece uma forma embutida de gerenciar autenticação, e o tutorial de banco de dados dele usa o "<code>"rusqlite"</code>" e cita SQLx e SeaORM entre as alternativas. As aplicações montam essas partes com outros crates: o exemplo de autenticação do Leptos e o guia de autenticação do Dioxus usam o "<code>"axum_session_auth"</code>" com SQLx."</p>
                        <p>"Eles não estão na seção Desempenho porque ela mede aplicações equivalentes atendendo requisições HTTP. O lado servidor de uma aplicação Leptos roda sobre Actix Web ou Axum, pelas integrações do Leptos, e o Dioxus Fullstack é construído sobre o Axum, que já é a referência do benchmark; uma aplicação equivalente ainda precisaria de ORM e autenticação montados à mão. As abordagens se complementam: uma interface em Leptos ou Dioxus pode consumir uma API HTTP do Rullst."</p>
                    </section>
                    {pt_topics::glossary()}
                    <section id="sources" aria-labelledby="sources-heading">
                        <h2 id="sources-heading">"Fontes"</h2>
                        <ul>
                            <li>"Rullst: "<a href="https://github.com/Rullst/Rullst#integrations">"integrações no README"</a>", "<a href="/Rullst/book/maturity.html">"níveis de maturidade"</a>", "<a href="/Rullst/book/compatibility-policy.html#supported-release-window">"janela de versões suportadas"</a>", "<a href="/Rullst/book/database-support.html">"suporte a bancos de dados"</a>", "<a href="https://crates.io/crates/rullst">"crates.io"</a>", "<a href="/Rullst/book/security-layers.html">"camadas de segurança"</a>", "<a href="/Rullst/book/capability-ledger.html">"estado das capacidades"</a>" (server-sent events e WebSockets) e "<a href="/Rullst/book/scope-and-limits.html#external-accounts-and-providers">"escopo e limites"</a>" (documentação em inglês)."</li>
                            <li>"Loco: "<a href="https://loco.rs/docs/">"documentação"</a>", "<a href="https://github.com/loco-rs/loco/tree/34fe822243e8dff5420ac1afdde893e165e99b64">"repositório no commit da versão 1.4.0"</a>" (a 1.4.0 não tem tag no Git), o "<a href="https://github.com/loco-rs/loco/blob/34fe822243e8dff5420ac1afdde893e165e99b64/CHANGELOG.md">"changelog"</a>", "<a href="https://crates.io/crates/loco-rs">"crates.io"</a>", a "<a href="https://loco.rs/docs/reference/middleware/">"referência de middleware"</a>", "<a href="https://loco.rs/docs/how-to/forgery-protection/">"proteção contra falsificação"</a>", "<a href="https://loco.rs/docs/how-to/verify-webhooks/">"webhooks assinados"</a>", "<a href="https://loco.rs/docs/how-to/jwt-auth/">"autenticação JWT"</a>", o "<a href="https://loco.rs/docs/tutorials/saas-with-auth/">"tutorial de autenticação"</a>", "<a href="https://loco.rs/docs/how-to/live-updates/">"atualizações de página ao vivo"</a>", "<a href="https://loco.rs/docs/how-to/websockets/">"WebSockets"</a>" e as "<a href="https://github.com/loco-rs/loco/blob/34fe822243e8dff5420ac1afdde893e165e99b64/Cargo.toml">"feature flags da 1.4.0"</a>"."</li>
                            <li>"Topcoat: "<a href="https://github.com/tokio-rs/topcoat/tree/v0.12.1">"repositório na v0.12.1"</a>" (README, "<code>"docs/"</code>", changelog), "<a href="https://docs.rs/topcoat/0.12.1">"docs.rs"</a>", "<a href="https://crates.io/crates/topcoat">"crates.io"</a>", os guias de "<a href="https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/session.md">"sessões"</a>", "<a href="https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/mail.md">"e-mail"</a>", "<a href="https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/view/live.md">"regiões ao vivo"</a>", "<a href="https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/datastar.md">"Datastar"</a>" e "<a href="https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/l10n.md">"localização"</a>", os exemplos de "<a href="https://github.com/tokio-rs/topcoat/tree/v0.12.1/examples/sse">"server-sent events"</a>" e de "<a href="https://github.com/tokio-rs/topcoat/tree/v0.12.1/examples/websocket">"WebSocket"</a>", e o "<a href="https://github.com/tokio-rs/toasty/tree/toasty-v0.11.0">"Toasty 0.11"</a>", a versão que ele usa (em inglês)."</li>
                            <li>"Laravel for Rust: "<a href="https://laravel.com/rust/docs">"documentação"</a>", "<a href="https://github.com/laravel/rust-framework/tree/v0.4.0">"repositório na v0.4.0"</a>" (README, "<code>"docs/"</code>", changelog, "<a href="https://github.com/laravel/rust-framework/blob/v0.4.0/CONTRIBUTING.md">"guia de contribuição"</a>"), "<a href="https://docs.rs/laravel-rust/0.4.0">"docs.rs"</a>", "<a href="https://crates.io/crates/laravel-rust">"crates.io"</a>", e os guias de "<a href="https://laravel.com/rust/docs/middleware">"middleware"</a>", "<a href="https://laravel.com/rust/docs/csrf">"CSRF"</a>", "<a href="https://laravel.com/rust/docs/authentication">"autenticação"</a>", "<a href="https://laravel.com/rust/docs/queues">"filas"</a>", "<a href="https://laravel.com/rust/docs/mail">"e-mail"</a>", "<a href="https://laravel.com/rust/docs/broadcasting">"broadcasting"</a>", "<a href="https://laravel.com/rust/docs/websockets">"WebSockets"</a>" e "<a href="https://laravel.com/rust/docs/deployment">"deploy"</a>" (em inglês)."</li>
                            <li>"Leptos: "<a href="https://book.leptos.dev/">"o livro do Leptos"</a>" ("<a href="https://book.leptos.dev/ssr/22_life_cycle.html">"o ciclo de vida de um carregamento de página"</a>", "<a href="https://book.leptos.dev/server/25_server_functions.html">"server functions"</a>", "<a href="https://book.leptos.dev/server/26_extractors.html">"extractors"</a>"), "<a href="https://github.com/leptos-rs/leptos/tree/v0.8.23/projects/session_auth_axum">"exemplo de autenticação na v0.8.23"</a>", "<a href="https://crates.io/crates/leptos">"crates.io"</a>"."</li>
                            <li>"Dioxus: "<a href="https://dioxuslabs.com/learn/0.7/">"documentação da 0.7"</a>" ("<a href="https://dioxuslabs.com/learn/0.7/guides/platforms/web/">"web"</a>", "<a href="https://dioxuslabs.com/learn/0.7/essentials/fullstack/axum/">"roteador e estado"</a>", "<a href="https://dioxuslabs.com/learn/0.7/essentials/fullstack/authentication/">"autenticação"</a>", "<a href="https://dioxuslabs.com/learn/0.7/tutorial/databases/">"bancos de dados"</a>"), "<a href="https://crates.io/crates/dioxus">"crates.io"</a>"."</li>
                        </ul>
                    </section>
                </main>
                {made_with::page_footer(cx, Lang::PtBr, "/pt-br/comparar/", ("/pt-br/", "Página inicial do Rullst"), "Fale com a equipe")}
            </body>
        </html>
    }
}
