//! Os temas da página de comparação em português: o que o Rullst, o Loco, o Topcoat e o Laravel
//! for Rust escolheram, com a vantagem e o custo de cada escolha; e o glossário da página.

use rullst::html;
use rullst::html::Markup;

use crate::pages::Lang;
use crate::pages::blocks::{self, Choice};

/// A seção "Tema a tema" de `/pt-br/comparar/`.
pub fn topics() -> Markup {
    html! {
        <section id="topics" aria-labelledby="topics-heading">
            <h2 id="topics-heading">"Tema a tema"</h2>
            {blocks::topic(Lang::PtBr,
                "topic-rendering",
                "Modelo de renderização",
                html! { <strong>"Em palavras simples: "</strong>"como uma página chega ao navegador: como HTML pronto, montado no servidor, ou como um programa que monta a página no navegador. Isso decide quanto JavaScript você escreve e envia. "<strong>"Com a "<a href="#term-html"><code>"html!"</code></a>" do Rullst, erros numa página são pegos na compilação, antes do deploy:"</strong>" uma variável ou campo com nome errado, um valor do tipo errado ou uma tag fechada no lugar errado vira erro de compilação, enquanto um "<a href="#term-template">"template"</a>" lido em tempo de execução só aponta o erro quando a página é renderizada. À parte disso, e como na maioria dos motores de template, os dados que a página insere passam por escape por padrão, então um texto digitado por um visitante aparece como texto em vez de rodar como script ("<a href="#term-xss">"XSS"</a>"). O custo é recompilar a cada mudança e uma sintaxe parecida com HTML, mas não idêntica." },
                [
                    Choice {
                        chose: html! { "HTML renderizado no servidor pela macro "<code>"html!"</code>", com escape por padrão, e htmx e a build CSP do Alpine.js para interatividade. Sem bundle no cliente por padrão. Desde a 13.1.0-rc.1, a "<code>"html!"</code>" escreve a página numa única "<code>"String"</code>" em vez de alocar uma para cada elemento. "<strong>"Sem amarras:"</strong>" a "<code>"html!"</code>" é o padrão dos projetos gerados, não uma obrigação; uma rota pode devolver HTML do Tera, do MiniJinja, do Askama ou do Maud, ou o starter API pode servir JSON para um frontend React, Vue ou Svelte." },
                        plus: html! { "A interface é escrita em Rust sem Node.js, npm ou um build de frontend separado; as páginas funcionam com pouco ou nenhum JavaScript, e o escape por padrão ajuda a evitar injeção de script (XSS), a menos que você marque o conteúdo como confiável." },
                        minus: html! { "Comportamento rico no navegador além de htmx e Alpine dá mais trabalho." },
                    },
                    Choice {
                        chose: html! { "Templates no servidor com Tera 2, por trás de um renderizador substituível. Também um modo SPA no cliente (React) e uma opção de embutir os assets no binário. Desde a 1.4.0, atualizações de página ao vivo no estilo do Turbo Streams, enviadas por server-sent events dentro de um processo." },
                        plus: html! { "Uma linguagem de templates conhecida, e a escolha entre páginas no servidor e uma SPA em React ao criar o projeto." },
                        minus: html! { "Uma SPA em React exige ferramentas de JavaScript próprias, então os dois estilos são uma decisão a tomar cedo; as atualizações ao vivo ainda não chegam a outros processos." },
                    },
                    Choice {
                        chose: html! { "Renderização no servidor com a macro "<code>"view!"</code>" e componentes assíncronos. As expressões "<code>"$(...)"</code>" são Rust com checagem de tipos, também traduzido para JavaScript para dar reatividade no navegador, sem bundle Wasm e sem etapa de build no cliente. Integrações opcionais com htmx, Alpine AJAX e Datastar." },
                        plus: html! { "Comportamento no navegador escrito em Rust, sem um build de cliente separado." },
                        minus: html! { "O README o descreve como inicial e experimental: espere mudanças que quebram a compatibilidade." },
                    },
                    Choice {
                        chose: html! { "Aplicações novas montam a interface com Inertia e React, TypeScript, Tailwind e Vite Plus (o Inertia também suporta Vue e Svelte); a renderização opcional dessas páginas no servidor roda um processo Node.js. Views renderizadas no servidor com sintaxe Jinja (MiniJinja), com escape por padrão, para páginas HTML (htmx incluído) e e-mails." },
                        plus: html! { "Uma interface no estilo de aplicação de página única sem escrever uma API JSON separada, e templates Jinja quando você quer páginas simples montadas no servidor." },
                        minus: html! { "O frontend padrão exige Node.js e npm além do Cargo, e a renderização de páginas Inertia no servidor exige um processo Node.js em produção." },
                    },
                ])}
            {blocks::topic(Lang::PtBr,
                "topic-database",
                "Banco de dados e ORM",
                html! { <strong>"Em palavras simples: "</strong>"a maioria das aplicações guarda os dados num banco de dados. Um ORM liga tabelas a tipos Rust para você escrever menos SQL, e os bancos que ele suporta decidem onde você pode rodar." },
                [
                    Choice {
                        chose: html! { "ORM próprio ("<code>"#[derive(Orm)]"</code>") sobre o SQLx para SQLite, PostgreSQL e MySQL/MariaDB, com migrações "<code>"Schema"</code>". Turso/libSQL, SurrealDB e estruturas de dados do Redis por adaptadores separados." },
                        plus: html! { "Um só ORM e um só sistema de migrações, do SQLite no seu computador ao PostgreSQL ou MySQL/MariaDB, com consultas parametrizadas pelo SQLx." },
                        minus: html! { "Um ORM escrito para o Rullst, e não um ORM de terceiros já estabelecido, então você aprende a API dele, e ele tem um único mantenedor." },
                    },
                    Choice {
                        chose: html! { "Sea-ORM 2.0 com migrações. O Loco 1.4.0 tem features de driver de banco para SQLite e PostgreSQL ("<code>"db-sqlite"</code>", "<code>"db-postgres"</code>")." },
                        plus: html! { "Usa um ORM que é um projeto à parte." },
                        minus: html! { "O MySQL não tem feature de driver no Loco 1.4.0, embora o próprio Sea-ORM o suporte." },
                    },
                    Choice {
                        chose: html! { "Sem ORM no crate "<code>"topcoat"</code>". "<code>"topcoat new --database toasty"</code>" gera uma aplicação que usa o Toasty sobre SQLite, com as migrações do Toasty." },
                        plus: html! { "Um projeto novo já começa com uma camada de banco e migrações ligadas." },
                        minus: html! { "Documentado só para SQLite pelo Toasty (o próprio Toasty também suporta PostgreSQL, MySQL e DynamoDB); uma integração melhor com o Toasty está no roadmap." },
                    },
                    Choice {
                        chose: html! { "ORM próprio (structs "<code>"#[model]"</code>"), um query builder e SQL puro, para PostgreSQL (o padrão das aplicações novas), MySQL/MariaDB e SQLite, cada um uma feature do Cargo, sobre os drivers "<code>"tokio-postgres"</code>", "<code>"mysql_async"</code>" e "<code>"rusqlite"</code>". As migrações usam um schema builder e são compiladas dentro do binário." },
                        plus: html! { "Nomes de colunas, relacionamentos e tipos são verificados em tempo de compilação, e os três bancos SQL mais comuns usam um só ORM." },
                        minus: html! { "Um ORM escrito para este framework, numa versão 0.x cuja documentação avisa sobre mudanças que quebram a compatibilidade antes da 1.0." },
                    },
                ])}
            {blocks::topic(Lang::PtBr,
                "topic-security",
                "Autenticação e padrões de segurança",
                html! { <strong>"Em palavras simples: "</strong>"o hash guarda senhas de modo que um banco roubado não as revele (Argon2 e bcrypt são deliberadamente lentos). Uma sessão criptografada faz com que um cookie roubado não possa ser lido nem alterado. Uma passkey troca a senha por uma chave no seu dispositivo. RBAC deixa papéis decidirem quem pode o quê, e OAuth2/OIDC é o \"entrar com o Google\". Cabeçalhos seguros, proteção CSRF e um WAF (um filtro de requisições hostis) bloqueiam ataques comuns. Uma proteção ligada em toda requisição também custa tempo em toda requisição." },
                [
                    Choice {
                        chose: html! { "Hash de senhas com Argon2 e sessões criptografadas no "<code>"rullst-auth"</code>"; passkeys, RBAC e login OAuth2/OIDC quando você precisar. Em todo starter gerado, o "<code>"Server"</code>" monta cabeçalhos seguros e proteção CSRF com double-submit em todos os ambientes, e um WAF que recusa requisições suspeitas em staging e produção e só as registra em desenvolvimento (no ambiente de teste ele não roda); o "<code>"rullst-security"</code>" acrescenta um bloqueio de tentativas de login (login jail) e mais camadas." },
                        plus: html! { "Toda aplicação gerada começa com cabeçalhos seguros, proteção CSRF e um WAF ligados, e um teste gerado que falha se eles forem removidos; login com senha, passkeys, RBAC e OAuth2/OIDC saem na mesma versão." },
                        minus: html! { "Toda requisição paga por elas, o que reduz a vazão (veja "<a href="#benchmarks">"Desempenho"</a>"). Um único mantenedor, nenhuma auditoria externa, e as regras de autorização da sua aplicação continuam sendo suas." },
                    },
                    Choice {
                        chose: html! { "JWT por padrão, com hash Argon2id e chaves de API. Todo app gerado com banco de dados já vem com cadastro, login, verificação de e-mail, redefinição de senha e magic links, como endpoints de uma API JSON em "<code>"/api/auth"</code>". Sessões opcionais, guardadas num cookie assinado ou criptografado ou, desde a 1.3.0, num armazenamento em banco de dados ou Redis com \"lembrar de mim\", e OAuth2 com presets de GitHub e Google. O middleware de cabeçalhos seguros (presets como "<code>"github"</code>" e "<code>"owasp"</code>") existe, mas vem desativado por padrão. Desde a 1.4.0, o middleware "<code>"forgery_protection"</code>" recusa requisições de outros sites que alteram estado (pelo "<code>"Sec-Fetch-Site"</code>", ou comparando "<code>"Origin"</code>" com "<code>"Host"</code>", com um modo opcional por token); ele vem desligado por padrão e ligado no starter com renderização no servidor. Ligados por padrão: limite de payload, captura de panics, ETag, ids de requisição, logs, um cabeçalho "<code>"X-Powered-By"</code>" e, fora de produção, uma página de fallback." },
                        plus: html! { "Cadastro, login, verificação de e-mail, redefinição de senha e magic links funcionam desde a primeira execução de um app com banco de dados, tokens sem estado servem bem a clientes de API, o starter com renderização no servidor recusa envios de formulário vindos de outros sites, e os cabeçalhos seguros têm presets prontos que você pode ligar." },
                        minus: html! { "Os cabeçalhos seguros ficam desligados até você ligá-los, os outros starters e as aplicações existentes não têm checagem de CSRF até você ligá-la, e nenhum WAF é documentado." },
                    },
                    Choice {
                        chose: html! { "Tokens de sessão com armazenamento que você fornece (login e logout, expiração deslizante e rotação de token), em cookies "<code>"__Host-"</code>", Secure, HttpOnly, SameSite=Lax. Uma política de origem padrão rejeita requisições entre origens que alterem estado. Autenticação está no roadmap; hash de senhas, cabeçalhos seguros e tokens CSRF não são documentados." },
                        plus: html! { "Configuração rigorosa de cookies e uma verificação de origem ligada por padrão, numa superfície pequena." },
                        minus: html! { "Ainda sem contas de usuário nem tratamento de senhas: você traz o armazenamento das sessões, o tratamento de senhas e os cabeçalhos. A política de origem não protege uma requisição GET que altere estado." },
                    },
                    Choice {
                        chose: html! { "Autenticação por sessão com cookies de \"lembrar de mim\", hash de senhas com bcrypt (custo 12 por padrão), redefinição de senha, verificação de e-mail, limite de tentativas de login e policies para autorização; login social com Google, GitHub e Microsoft; tokens de API por um request guard que você escreve. Ligados por padrão: cookies criptografados, sessões (guardadas no banco de dados nas aplicações novas), proteção CSRF nas rotas web (uma checagem de mesma origem pelo "<code>"Sec-Fetch-Site"</code>", senão o token da sessão), "<code>"X-Frame-Options: SAMEORIGIN"</code>" e "<code>"X-Content-Type-Options: nosniff"</code>" em toda resposta, e uma checagem de hosts confiáveis. Um WAF não é documentado." },
                        plus: html! { "Login com senha, redefinição, verificação de e-mail e proteção CSRF fazem parte do framework, e a proteção CSRF vem ligada por padrão nas rotas do navegador." },
                        minus: html! { "Aplicações novas não têm páginas de login, cadastro ou logout: você escreve essas rotas (a organização Laravel publica um starter kit com cadastro, login, logout e redefinição de senha, "<a href="https://github.com/laravel/laravel-rust-flux-react">"laravel-rust-flux-react"</a>", fixado no "<code>"laravel-rust"</code>" 0.1 e não oferecido pelo "<code>"laravel new"</code>"). Dois cabeçalhos de segurança vêm ligados por padrão (uma Content-Security-Policy é um middleware que você escreve), e nenhum WAF é documentado." },
                    },
                ])}
            {blocks::topic(Lang::PtBr,
                "topic-jobs",
                "Jobs em segundo plano",
                html! { <strong>"Em palavras simples: "</strong>"trabalho que não deve fazer o visitante esperar, como enviar e-mail ou rodar uma tarefa noturna. Uma fila guarda esses jobs e os executa em segundo plano, tentando de novo quando um falha." },
                [
                    Choice {
                        chose: html! { "Filas no "<code>"rullst-core"</code>" (em processo, SQLite e Redis). O "<code>"rullst-messaging"</code>" acrescenta novas tentativas, filas de mensagens mortas, um relay de outbox e mensageria com Redis Streams." },
                        plus: html! { "Filas em processo e em SQLite não exigem outro serviço, e o "<code>"rullst-messaging"</code>" tenta de novo os jobs que falham e guarda os que continuam falhando em filas de mensagens mortas para inspeção." },
                        minus: html! { "Redis Streams é o único adaptador de broker remoto, e o relay de outbox não faz do banco e do broker uma única transação atômica." },
                    },
                    Choice {
                        chose: html! { "Filas em Redis, PostgreSQL ou SQLite, modos em processo e um agendador no estilo cron." },
                        plus: html! { "Um agendador para jobs recorrentes e a escolha entre três armazenamentos de fila." },
                        minus: html! { "Outros brokers não são documentados." },
                    },
                    Choice {
                        chose: html! { "Não embutido. Jobs em segundo plano estão no roadmap." },
                        plus: html! { "Nada a configurar se você não precisa de jobs." },
                        minus: html! { "Traga a sua fila, ou espere o item do roadmap." },
                    },
                    Choice {
                        chose: html! { "Filas numa tabela do banco de dados (o padrão), no Redis, no Amazon SQS ou nas filas gerenciadas do Laravel Cloud, com jobs que falharam guardados para tentar de novo, lotes de jobs e jobs únicos; um agendador, workflows duráveis e tarefas em segundo plano dentro do processo." },
                        plus: html! { "Uma fila no banco de dados não exige outro serviço, a mesma API alcança Redis, SQS ou uma fila gerenciada, e workflows duráveis vêm embutidos." },
                        minus: html! { "Os workers da fila são um processo separado para rodar e reiniciar a cada deploy, e o agendador precisa de uma entrada no cron rodando a cada minuto (ou do Laravel Cloud)." },
                    },
                ])}
            {blocks::topic(Lang::PtBr,
                "topic-mail",
                "E-mail",
                html! { <strong>"Em palavras simples: "</strong>"redefinição de senha e recibos são e-mails. Um motor de e-mail preenche um template e entrega a mensagem a um serviço de envio." },
                [
                    Choice {
                        chose: html! { <code>"rullst-mail"</code>": e-mail com templates por Resend, AWS SES, SendPulse ou SMTP, entregue em segundo plano, com supressão de destinatários e um kit de conformidade para o seu próprio transporte." },
                        plus: html! { "Trocar entre Resend, SMTP, AWS SES e SendPulse é configuração, a supressão de destinatários impede envios para endereços bloqueados ou descadastrados, e staging e produção falham fechados quando falta a chave do provedor, em vez de fingir a entrega." },
                        minus: html! { "Resend e SMTP são usados pelas aplicações em produção do mantenedor; o SendPulse tem uma rodada manual no plano de demonstração (22 de dezembro de 2026), e o AWS SES só foi testado offline." },
                    },
                    Choice {
                        chose: html! { "Um enviador SMTP embutido que envia pela fila de jobs, com modo stub para testes. Um recurso opcional de notificações acrescenta Slack e webhooks." },
                        plus: html! { "O e-mail passa pela fila de jobs, e o stub facilita os testes." },
                        minus: html! { "SMTP é o transporte documentado para entrega real." },
                    },
                    Choice {
                        chose: html! { "Um recurso opcional de e-mail com transportes SMTP, de arquivo (.eml) e em memória." },
                        plus: html! { "Os transportes de arquivo e em memória deixam testar e-mail sem enviar nada." },
                        minus: html! { "SMTP é o único dos três que envia e-mail de verdade." },
                    },
                    Choice {
                        chose: html! { "Mailables renderizados a partir de views e enviados pelo Resend ou pelo Amazon SES, na hora ou pela fila; o mailer padrão "<code>"log"</code>" escreve cada e-mail no log em vez de enviá-lo. As notificações acrescentam mensagens de texto pelo Telnyx e o Slack." },
                        plus: html! { "O Resend só precisa de uma chave de API, e um fake de e-mail registra as mensagens nos testes." },
                        minus: html! { "Nenhum transporte SMTP vem incluído: SMTP ou outro provedor exige escrever um transporte." },
                    },
                ])}
            {blocks::topic(Lang::PtBr,
                "topic-billing",
                "Pagamentos e cobrança",
                html! { <strong>"Em palavras simples: "</strong>"cobrar clientes, receber com segurança as notificações do provedor de pagamento (webhooks) e controlar o que cada cliente pode usar." },
                [
                    Choice {
                        chose: html! { <code>"rullst-capital"</code>": adaptadores de Stripe e InfinitePay, webhooks verificados com proteção contra repetição, cotas, direitos de uso e faturas." },
                        plus: html! { "Stripe (assinaturas de webhook verificadas, proteção contra repetição) e Pix e cartão de crédito pela InfinitePay (cada pagamento confirmado com a InfinitePay) estão prontos para uso, com cotas, direitos de uso e faturas em unidades menores da moeda." },
                        minus: html! { "O Stripe tem compras reais no SaaS do mantenedor, mas nenhum teste automatizado contra uma conta real; o InfinitePay foi validado com um pagamento Pix real e um pagamento real no cartão de crédito. Outro gateway significa escrever um adaptador." },
                    },
                    Choice {
                        chose: html! { "Não documentado. Desde a 1.4.0, um extractor "<code>"SignedWebhook"</code>" verifica assinaturas HMAC-SHA256 de webhooks (no estilo do GitHub e no estilo do Stripe, com timestamp) com comparação em tempo constante e uma janela contra repetição." },
                        plus: html! { "Webhooks recebidos, inclusive os de um provedor de pagamento, podem ser verificados com um extractor embutido." },
                        minus: html! { "Você constrói a integração de pagamento em si." },
                    },
                    Choice {
                        chose: html! { "Não documentado." },
                        plus: html! { "Nenhum código de pagamento no framework: use a biblioteca de qualquer provedor." },
                        minus: html! { "Você constrói e protege a integração, webhooks incluídos." },
                    },
                    Choice {
                        chose: html! { "Não documentado. O guia de CSRF mostra como excluir a rota de um webhook do Stripe e diz para verificar a assinatura do provedor no lugar." },
                        plus: html! { "Nenhum código de pagamento no framework: use a biblioteca de qualquer provedor." },
                        minus: html! { "Você constrói e protege a integração, webhooks incluídos." },
                    },
                ])}
            {blocks::topic(Lang::PtBr,
                "topic-admin",
                "Admin e observabilidade",
                html! { <strong>"Em palavras simples: "</strong>"uma tela de admin deixa a equipe editar dados sem código. Observabilidade é como você vê o que a aplicação em execução está fazendo: logs, verificações de saúde e traces." },
                [
                    Choice {
                        chose: html! { "Nexus, um admin gerado para os modelos registrados; Studio, uma sala de controle local para desenvolvimento; exportação OpenTelemetry para traces distribuídos, testada na CI contra um OpenTelemetry Collector em um contêiner local." },
                        plus: html! { "A equipe ganha um admin (Nexus) para os modelos que você registra, o Studio mostra tabelas, filas, requisições e eventos de segurança durante o desenvolvimento, e os traces são exportados em OpenTelemetry." },
                        minus: html! { "O Studio é uma ferramenta local de desenvolvimento, não um painel de produção, e o admin é mais uma superfície a proteger com papéis." },
                    },
                    Choice {
                        chose: html! { "Nenhuma interface de admin documentada. Logs com "<code>"tracing"</code>", endpoints "<code>"/_ping"</code>", "<code>"/_health"</code>" e "<code>"/_readiness"</code>" e "<code>"cargo loco doctor"</code>"." },
                        plus: html! { "Endpoints de saúde que um balanceador de carga pode usar e um comando que verifica a sua configuração." },
                        minus: html! { "Sem interface de admin: você constrói ou adiciona uma." },
                    },
                    Choice {
                        chose: html! { "Nenhum framework de admin (existe uma aplicação de demonstração de admin). Logs e um endpoint de saúde embutido não são documentados (os exemplos dele escrevem uma rota "<code>"/api/health"</code>" à mão); a geração de OpenAPI chegou na 0.12.1." },
                        plus: html! { "Pode gerar uma descrição OpenAPI da sua API." },
                        minus: html! { "Admin, orientação sobre logs e um endpoint de saúde embutido não são documentados." },
                    },
                    Choice {
                        chose: html! { "Nenhuma interface de admin documentada. Logs estruturados (na saída de erro padrão ou em arquivos diários, como texto ou JSON), exportação de traces OpenTelemetry pela feature "<code>"opentelemetry"</code>", uma rota de saúde "<code>"/up"</code>" e uma página de erro detalhada no modo de depuração." },
                        plus: html! { "Requisições, comandos, jobs e consultas ao banco emitem spans sem instrumentação manual assim que o exportador é ligado." },
                        minus: html! { "Sem interface de admin: você constrói ou adiciona uma." },
                    },
                ])}
            {blocks::topic(Lang::PtBr,
                "topic-cli",
                "CLI e geradores",
                html! { <strong>"Em palavras simples: "</strong>"uma ferramenta de linha de comando cria o projeto e escreve código repetitivo (modelos, controllers) para você começar de uma estrutura que funciona." },
                [
                    Choice {
                        chose: html! { <code>"cargo rullst new"</code>" (starters Blank, API e SaaS) e geradores "<code>"make:*"</code>" para modelos, migrações, controllers, resources, workers, e-mail, cobrança, MFA, OAuth e mais; "<code>"dev"</code>", "<code>"doctor"</code>" e "<code>"upgrade"</code>" assistido." },
                        plus: html! { "Um comando cria uma aplicação Blank, API ou SaaS com testes e CI, o "<code>"make:*"</code>" escreve Rust comum no seu repositório, e o "<code>"cargo rullst upgrade"</code>" lista, linha por linha, cada mudança que uma atualização exige." },
                        minus: html! { "Muitos comandos para aprender, e o código gerado é seu para manter." },
                    },
                    Choice {
                        chose: html! { <code>"loco new"</code>" (SaaS com renderização no servidor e no cliente, REST API, templates leve e avançado) e "<code>"cargo loco generate"</code>" para modelos, migrações, scaffolds, controllers, tarefas, workers, mailers e arquivos de deploy." },
                        plus: html! { "Geradores no estilo Rails para quase tudo, arquivos de deploy incluídos." },
                        minus: html! { "Os geradores só rodam em builds de debug, e o "<code>"loco new"</code>" não tem opção de template: ele pergunta qual usar, a menos que "<code>"--db"</code>", "<code>"--bg"</code>" e "<code>"--assets"</code>" sejam todos informados." },
                    },
                    Choice {
                        chose: html! { <code>"topcoat new"</code>", "<code>"dev"</code>", "<code>"fmt"</code>", "<code>"ui"</code>" (copia componentes para o projeto), "<code>"asset bundle"</code>" e "<code>"l10n check"</code>". Geradores de modelo ou controller não são documentados." },
                        plus: html! { "Componentes copiados para o seu projeto são código seu, e os arquivos de tradução podem ser verificados." },
                        minus: html! { "Você escreve modelos e controllers à mão." },
                    },
                    Choice {
                        chose: html! { "A CLI do Laravel, instalada por um script do laravel.com, tem três comandos: o "<code>"laravel new"</code>" baixa a versão mais recente do starter "<code>"laravel/rust"</code>" (Inertia, React, TypeScript e Tailwind, em PostgreSQL por padrão), o "<code>"laravel dev"</code>" o executa, e qualquer outro nome roda um dos comandos da própria aplicação ("<code>"migrate"</code>", "<code>"route:list"</code>", "<code>"queue:work"</code>" e outros). A CLI não tem geradores "<code>"make:*"</code>"; o único da aplicação é o "<code>"make:migration"</code>". Toda aplicação nova traz um "<code>"AGENTS.md"</code>" e oito Agent Skills para agentes de programação, e o starter tem testes e um workflow de CI." },
                        plus: html! { "O "<code>"laravel dev"</code>" roda o servidor, um worker da fila e o Vite Plus juntos e recompila a aplicação quando o código muda; as skills incluídas dizem a um agente de programação as convenções do framework." },
                        minus: html! { "Sem geradores de modelos, handlers ou policies: você ou um agente de programação os escrevem." },
                    },
                ])}
            {blocks::topic(Lang::PtBr,
                "topic-deployment",
                "Orientação de deploy",
                html! { <strong>"Em palavras simples: "</strong>"colocar a aplicação numa máquina que as pessoas alcancem: um build, um servidor, HTTPS e um modo de reiniciá-la." },
                [
                    Choice {
                        chose: html! { "Guias para DigitalOcean, Hetzner, Oracle Cloud e Google Cloud, e um Dockerfile, Compose e Caddy gerados. A CI testa o deploy em VM gerado dos starters Blank e SaaS, em SQLite, com Docker e Podman somente em um runner x86_64. As aplicações em produção do mantenedor, Academy, capoeira e vene.win, rodam em uma máquina Arm Oracle Ampere A1, atrás de um Caddy compartilhado com certificados Let's Encrypt; nenhum teste da CI roda em Arm. Os guias de provedores foram escritos a partir da documentação dos provedores, sem serem seguidos de ponta a ponta em contas reais." },
                        plus: html! { "Os projetos geram um Dockerfile, Compose e Caddy (HTTPS automático) para uma VPS comum, o fluxo de contêiner é testado na CI com Docker e Podman, e as aplicações em produção do mantenedor rodam a mesma configuração." },
                        minus: html! { "Máquinas Arm, domínios reais e Let's Encrypt, contas de provedores, reinicializações e deploys com PostgreSQL ou MySQL não são testados na CI, e os guias de provedores não foram experimentados em contas reais." },
                    },
                    Choice {
                        chose: html! { "Um binário de release, mais configurações geradas de Docker, nginx ou AWS Lambda, e "<code>"loco doctor"</code>" antes de ir ao ar." },
                        plus: html! { "Arquivos de deploy gerados e um comando que verifica a configuração." },
                        minus: html! { "A CI dele compila a imagem Docker gerada toda noite para uma aplicação SQLite nova; nenhum dos workflows dele executa essa imagem nem faz o deploy das configurações de nginx ou Lambda." },
                    },
                    Choice {
                        chose: html! { "A documentação de deploy está no roadmap. Um exemplo em Cloudflare Workers e hospedagem própria por "<code>"serve()"</code>" ou "<code>"Router::handle"</code>"." },
                        plus: html! { "Um exemplo o roda no Cloudflare Workers, e você pode hospedá-lo do seu jeito." },
                        minus: html! { "Ainda sem guia de deploy." },
                    },
                    Choice {
                        chose: html! { "Um guia de deploy: um binário de release com as migrações compiladas dentro, rodando ao lado de "<code>"public/"</code>", "<code>"resources/views/"</code>" e "<code>"storage/"</code>" sob um gerenciador de processos como o systemd, atrás de um balanceador de carga para o HTTPS, com uma entrada no cron para o agendador. O Laravel Cloud, uma plataforma gerenciada da equipe por trás do Laravel, é a recomendação documentada. Nenhum Dockerfile ou outro arquivo de deploy é gerado." },
                        plus: html! { "Deploy a cada push numa plataforma gerenciada da mesma equipe, ou um binário no seu próprio servidor, com desligamento gracioso e limite de conexões embutidos." },
                        minus: html! { "Nos seus próprios servidores, o HTTPS, o proxy reverso e os contêineres ficam por sua conta; o Laravel Cloud é um serviço comercial." },
                    },
                ])}
            {blocks::topic(Lang::PtBr,
                "topic-stability",
                "Estabilidade, versionamento e janela de suporte",
                html! { <strong>"Em palavras simples: "</strong>"o quanto uma atualização pode quebrar o seu código e por quanto tempo uma versão continua recebendo correções." },
                [
                    Choice {
                        chose: html! { "A 13.0.0 está estável (publicada em 4 de dezembro de 2026), mantendo o mesmo código Rust da 13.0.0-rc.2 depois do congelamento na 13.0.0-alpha.6 e de dois release candidates. A 13.1.0-rc.1, primeiro release candidate da versão menor compatível 13.1, foi publicada em 17 de dezembro de 2026; uma aplicação 13.0 mantém os padrões da 13.0 a menos que defina "<code>"[app] behavior = \"13.1\""</code>". Dez "<a href="https://github.com/Rullst/Rullst/security/advisories">"alertas de segurança"</a>" publicados em 17 de dezembro de 2026 afetam as versões até a 13.0.0 e só estão corrigidos na 13.1.0-rc.1; um tem gravidade alta (endpoints de máquina com placeholders no caminho pulavam a autenticação para segmentos com ponto ou vazios), e um é um desvio do WAF do Core (strings escapadas em corpos JSON que o "<code>"serde_json::Value"</code>" não consegue ler não eram inspecionadas). A política de segurança dele diz que a 13.0.0 não recebe correção para eles, então a versão a instalar hoje é a 13.1.0-rc.1, um release candidate. O mantenedor pretende manter a 13.x como linha ativa por 12 meses e depois dar correções de segurança por mais 1 a 3 meses após a 14.0.0 (uma intenção, não uma garantia). Versionamento Semântico; MSRV Rust 1.96." },
                        plus: html! { "Uma janela de suporte escrita (uma intenção, não uma garantia), Versionamento Semântico, um checklist de migração da v12 para a v13 e o "<code>"cargo rullst upgrade"</code>"." },
                        minus: html! { "A 13.0 é o primeiro lançamento estável da linha, e as correções dos alertas de 17 de dezembro só estão num release candidate. O crates.io mostra 54 versões do "<code>"rullst"</code>" desde 25 de maio de 2026 (44 delas antes da 13.x), nas versões maiores 0, 1, 2, 3, 4, 5, 12 e 13: a 1.0.0 no primeiro dia, e a 12.x de 13 de setembro de 2026 até o fim do suporte em 16 de outubro de 2026." },
                    },
                    Choice {
                        chose: html! { "A 1.0.0 (julho de 2026) foi a primeira versão estável; a 1.4.0 foi publicada em 30 de novembro de 2026. As notas de atualização listam as mudanças que quebram a compatibilidade; uma declaração de semver e uma janela de suporte não são documentadas. MSRV Rust 1.94." },
                        plus: html! { "Uma linha 1.x estável com notas de atualização e um requisito de compilador mais antigo que o dos outros." },
                        minus: html! { "Nenhuma janela de suporte é documentada, e versões menores ainda podem quebrar código: a 1.4.0 mudou a assinatura de "<code>"OAuthHandler::on_failure"</code>"." },
                    },
                    Choice {
                        chose: html! { "O README diz: inicial e experimental, espere mudanças que quebram a compatibilidade. O changelog diz que segue o Versionamento Semântico e marca o que quebra. Nenhuma janela de suporte documentada. MSRV Rust 1.99." },
                        plus: html! { "O changelog marca o que quebra." },
                        minus: html! { "Espere mudanças que quebram a compatibilidade, e ele exige um compilador Rust bem recente." },
                    },
                    Choice {
                        chose: html! { "A documentação diz que ele está em beta: versões anteriores à 1.0 podem trazer mudanças que quebram APIs e configuração. Dez versões da 0.1.0 (29 de novembro de 2026) à 0.4.0 (16 de dezembro de 2026). Cada versão traz o seu registro de atualização dentro do crate, e as aplicações novas incluem uma Agent Skill que guia um agente de programação nas atualizações. Uma declaração de semver e uma janela de suporte não são documentadas. MSRV Rust 1.99." },
                        plus: html! { "As notas de atualização da versão exata que você instala vêm junto com o crate." },
                        minus: html! { "Espere mudanças que quebram a compatibilidade e versões frequentes antes da 1.0, e ele exige um compilador Rust bem recente." },
                    },
                ])}
            {blocks::topic(Lang::PtBr,
                "topic-maturity",
                "Maturidade e comunidade",
                html! { <strong>"Em palavras simples: "</strong>"uma comunidade maior significa mais respostas, exemplos e gente corrigindo bugs; uma menor significa que você pode ficar por conta própria." },
                [
                    Choice {
                        chose: html! { "Publicado pela primeira vez em 25 de maio de 2026. Licença MIT. 21 estrelas no GitHub e 8 colaboradores em 17 de dezembro de 2026: o mantenedor, dois agentes de programação de IA (um deles uma conta de bot), duas contas de bot (Dependabot e GitHub Actions) e outras três pessoas. O mantenedor escreveu 5.506 dos 5.641 commits que o GitHub conta." },
                        plus: html! { "Licença MIT, e o nível de maturidade de cada pacote (Core ou Extension) e as evidências de teste são documentados." },
                        minus: html! { "A menor comunidade dos quatro, um único mantenedor que é um ponto único de falha e nenhuma auditoria externa." },
                    },
                    Choice {
                        chose: html! { "Primeira versão em novembro de 2023. Licença Apache-2.0. 9.809 estrelas no GitHub e 157 colaboradores em 17 de dezembro de 2026." },
                        plus: html! { "A maior comunidade dos quatro e o histórico de versões mais longo." },
                        minus: html! { "Dois colaboradores escreveram 1.384 dos 1.885 commits que o GitHub conta." },
                    },
                    Choice {
                        chose: html! { "Repositório criado em abril de 2026, primeira versão funcional em julho de 2026, na organização tokio-rs do GitHub. Licença MIT. 7.592 estrelas no GitHub e 42 colaboradores em 17 de dezembro de 2026." },
                        plus: html! { "Mantido dentro da organização tokio-rs, com uma base de colaboradores crescente." },
                        minus: html! { "Um projeto jovem na versão 0.x; um colaborador escreveu 973 dos 1.072 commits que o GitHub conta." },
                    },
                    Choice {
                        chose: html! { "Da organização Laravel no GitHub, que também publica o framework PHP Laravel. Repositório criado em outubro de 2026, publicado pela primeira vez no crates.io em 29 de novembro de 2026. Licença MIT. 1.379 estrelas no GitHub e 76 colaboradores em 17 de dezembro de 2026 (3.647 estrelas para o starter, "<code>"laravel/rust"</code>", que o "<code>"laravel new"</code>" oferece marcar com estrela pela CLI do GitHub, então as contagens de estrelas não são comparáveis). Duas contas escreveram 2.436 dos 2.595 commits que o GitHub conta: "<code>"ampagent"</code>" (1.837) e "<code>"taylorotwell"</code>" (599). Os 76 colaboradores incluem autores externos de pull requests aceitos em dezembro de 2026; o guia de contribuição adicionado em 15 de dezembro de 2026 diz que ele não aceita mais pull requests de colaboradores externos: a equipe do Laravel aprova issues, e um agente escreve cada mudança." },
                        plus: html! { "Apoiado pela equipe por trás do Laravel, com 70 guias que vêm dentro do crate, na versão correspondente." },
                        minus: html! { "O mais novo dos quatro, e colaboradores externos podem abrir issues, mas não pull requests." },
                    },
                ])}
        </section>
    }
}

/// The glossary of `/pt-br/comparar/`: one plain line for each technical term, with the same entry
/// ids (`term-…`) as the English page.
pub fn glossary() -> Markup {
    html! {
        <section id="glossary" aria-labelledby="glossary-heading">
            <h2 id="glossary-heading">"Glossário"</h2>
            <p>"Uma linha simples para cada palavra técnica desta página."</p>
            <dl class="compare-glossary">
                <div id="term-csrf"><dt>"CSRF"</dt><dd>"Falsificação de requisição entre sites: outro site faz o navegador de um visitante autenticado enviar um formulário para o seu site sem que ele saiba. A proteção contra CSRF recusa esses envios forjados."</dd></div>
                <div id="term-waf"><dt>"WAF"</dt><dd>"Firewall de aplicação web: um filtro que examina cada requisição e bloqueia as que seguem padrões conhecidos de ataque, como injeção de SQL."</dd></div>
                <div id="term-headers"><dt>"Cabeçalhos de segurança e CSP"</dt><dd>"Instruções enviadas com cada página que mandam o navegador aplicar regras de segurança; a Content Security Policy (CSP) lista de onde a página pode carregar scripts, estilos e imagens."</dd></div>
                <div id="term-xss"><dt>"XSS e escape"</dt><dd>"Cross-site scripting: o script de um atacante roda na sua página, geralmente por meio de um texto que alguém digitou. O escape torna esse texto inofensivo antes de a página mostrá-lo."</dd></div>
                <div id="term-template"><dt>"Template"</dt><dd>"O HTML de uma página com lacunas que a aplicação preenche com dados, como o nome de um usuário, cada vez que envia a página. Tera e Jinja são linguagens de template; a "<code>"html!"</code>" do Rullst escreve templates em Rust."</dd></div>
                <div id="term-html"><dt><code>"html!"</code></dt><dd>"A macro do Rullst para escrever o HTML de uma página dentro do código Rust. O compilador a confere na compilação, todo valor inserido passa por escape, a menos que você o marque como confiável, e "<code>"@if"</code>", "<code>"@for"</code>" e "<code>"@match"</code>" cuidam de condições e listas. Desde a 13.1.0-rc.1 ela escreve a página numa única "<code>"String"</code>". É o padrão, não uma obrigação: uma rota pode devolver HTML de outra biblioteca de templates, ou JSON para um frontend React, Vue ou Svelte."</dd></div>
                <div id="term-session"><dt>"Sessão"</dt><dd>"Como um site lembra que você entrou na sua conta, geralmente com um cookie que o navegador devolve a cada requisição."</dd></div>
                <div id="term-jwt"><dt>"JWT"</dt><dd>"JSON Web Token: um token assinado que um cliente envia em cada requisição para provar quem é, comum em apps móveis e APIs."</dd></div>
                <div id="term-orm"><dt>"ORM"</dt><dd>"Mapeamento objeto-relacional: código que liga as tabelas do banco de dados a tipos do seu programa, para você escrever menos SQL à mão."</dd></div>
                <div id="term-migration"><dt>"Migração"</dt><dd>"Um script versionado que muda a estrutura do banco de dados (uma tabela ou coluna nova) do mesmo jeito em todas as máquinas."</dd></div>
                <div id="term-queue"><dt>"Fila e fila de mensagens mortas"</dt><dd>"Uma fila guarda trabalho para rodar em segundo plano; uma fila de mensagens mortas (dead-letter queue) guarda os jobs que continuaram falhando, para alguém examiná-los."</dd></div>
                <div id="term-scheduler"><dt>"Agendador e cron"</dt><dd>"Um agendador roda uma tarefa em horários definidos, como toda noite às 2h; o cron é a ferramenta clássica do Unix para isso, e o seu jeito de escrever esses horários."</dd></div>
                <div id="term-spa"><dt>"SPA"</dt><dd>"Aplicação de página única: o navegador baixa um programa JavaScript que monta todas as páginas sozinho e conversa com o servidor por uma API."</dd></div>
                <div id="term-inertia"><dt>"Inertia"</dt><dd>"Uma biblioteca que permite ao código do servidor entregar páginas a uma interface em React, Vue ou Svelte sem uma API separada."</dd></div>
                <div id="term-htmx"><dt>"htmx e Alpine.js"</dt><dd>"Duas bibliotecas JavaScript pequenas, controladas por atributos HTML: o htmx busca HTML no servidor e troca uma parte da página; o Alpine.js adiciona pequenas interações, como menus que abrem e fecham."</dd></div>
                <div id="term-wasm"><dt>"Wasm"</dt><dd>"WebAssembly: um formato que permite rodar no navegador código compilado de linguagens como Rust."</dd></div>
                <div id="term-sse"><dt>"SSE e WebSockets"</dt><dd>"Server-sent events: uma conexão que o navegador mantém aberta para o servidor enviar atualizações à página, como uma mensagem nova. Um WebSocket é uma conexão parecida que leva mensagens nos dois sentidos."</dd></div>
                <div id="term-tokio"><dt>"Tokio"</dt><dd>"A biblioteca Rust que roda muitas tarefas de rede ao mesmo tempo (um runtime assíncrono); os quatro frameworks são construídos sobre ela."</dd></div>
                <div id="term-rc"><dt>"Release candidate"</dt><dd>"Uma prévia da próxima versão, publicada para as pessoas testarem antes da versão final; ela ainda pode mudar."</dd></div>
                <div id="term-semver"><dt>"Mudança incompatível e semver"</dt><dd>"Uma mudança incompatível (breaking change) é uma atualização que obriga você a mudar o seu próprio código. O Versionamento Semântico (semver) a anuncia aumentando o primeiro número (2.0.0 depois da 1.x); antes da 1.0, qualquer versão pode quebrar."</dd></div>
                <div id="term-msrv"><dt>"MSRV"</dt><dd>"Versão mínima suportada do Rust: o compilador Rust mais antigo que consegue compilar o framework."</dd></div>
                <div id="term-ci"><dt>"CI"</dt><dd>"Integração contínua: builds e testes que rodam automaticamente a cada mudança no código."</dd></div>
                <div id="term-vps"><dt>"VPS"</dt><dd>"Servidor virtual privado: uma máquina virtual alugada onde você mesmo instala e roda a sua aplicação."</dd></div>
                <div id="term-proxy"><dt>"Proxy reverso e HTTPS"</dt><dd>"Um proxy reverso (como o Caddy ou o nginx) recebe as requisições dos visitantes na frente da aplicação e as repassa; ele costuma cuidar do HTTPS, a conexão criptografada por trás do cadeado do navegador."</dd></div>
                <div id="term-openapi"><dt>"OpenAPI"</dt><dd>"Uma descrição padrão de uma API HTTP, legível por máquinas, a partir da qual se pode gerar documentação e código de cliente."</dd></div>
                <div id="term-axum"><dt>"Axum"</dt><dd>"Um framework web Rust pequeno, do projeto Tokio. O Rullst e o Loco são construídos sobre ele, e a seção Desempenho o usa como referência (1,00×)."</dd></div>
            </dl>
        </section>
    }
}
