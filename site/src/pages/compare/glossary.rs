//! The glossary of the comparison pages: one plain line for each term the page uses, in both
//! languages. Both pages give every entry the same id (`term-…`), so the at-a-glance table and
//! the topics can link a term in either language.

use rullst::html;
use rullst::html::Markup;

use crate::pages::Lang;

/// One entry: its id, then the term and its explanation in English and in Portuguese.
struct Term {
    id: &'static str,
    en: (&'static str, &'static str),
    pt: (&'static str, &'static str),
}

const TERMS: [Term; 24] = [
    Term {
        id: "term-csrf",
        en: (
            "CSRF",
            "Cross-site request forgery: another website makes a signed-in visitor's browser submit a form to your site without the visitor knowing. CSRF protection refuses those forged submissions.",
        ),
        pt: (
            "CSRF",
            "Falsificação de requisição entre sites: outro site faz o navegador de um visitante autenticado enviar um formulário para o seu site sem que ele saiba. A proteção contra CSRF recusa esses envios forjados.",
        ),
    },
    Term {
        id: "term-waf",
        en: (
            "WAF",
            "Web application firewall: a filter that looks at each request and blocks the ones that match known attack patterns, such as SQL injection.",
        ),
        pt: (
            "WAF",
            "Firewall de aplicação web: um filtro que examina cada requisição e bloqueia as que seguem padrões conhecidos de ataque, como injeção de SQL.",
        ),
    },
    Term {
        id: "term-headers",
        en: (
            "Security headers and CSP",
            "Instructions sent with every page that tell the browser to apply safety rules; the Content Security Policy (CSP) lists where the page may load scripts, styles and images from.",
        ),
        pt: (
            "Cabeçalhos de segurança e CSP",
            "Instruções enviadas com cada página que mandam o navegador aplicar regras de segurança; a Content Security Policy (CSP) lista de onde a página pode carregar scripts, estilos e imagens.",
        ),
    },
    Term {
        id: "term-xss",
        en: (
            "XSS and escaping",
            "Cross-site scripting: an attacker's script runs in your page, usually through text a user typed. Escaping turns such text into harmless characters before the page shows it.",
        ),
        pt: (
            "XSS e escape",
            "Cross-site scripting: o script de um atacante roda na sua página, geralmente por meio de um texto que alguém digitou. O escape torna esse texto inofensivo antes de a página mostrá-lo.",
        ),
    },
    Term {
        id: "term-session",
        en: (
            "Session",
            "How a site remembers that you signed in, usually with a cookie your browser sends back with every request.",
        ),
        pt: (
            "Sessão",
            "Como um site lembra que você entrou na sua conta, geralmente com um cookie que o navegador devolve a cada requisição.",
        ),
    },
    Term {
        id: "term-jwt",
        en: (
            "JWT",
            "JSON Web Token: a signed token a client sends with each request to prove who it is, common for mobile apps and APIs.",
        ),
        pt: (
            "JWT",
            "JSON Web Token: um token assinado que um cliente envia em cada requisição para provar quem é, comum em apps móveis e APIs.",
        ),
    },
    Term {
        id: "term-orm",
        en: (
            "ORM",
            "Object-relational mapper: code that maps database tables to types in your program, so you write less SQL by hand.",
        ),
        pt: (
            "ORM",
            "Mapeamento objeto-relacional: código que liga as tabelas do banco de dados a tipos do seu programa, para você escrever menos SQL à mão.",
        ),
    },
    Term {
        id: "term-migration",
        en: (
            "Migration",
            "A versioned script that changes the structure of the database (a new table or column) the same way on every machine.",
        ),
        pt: (
            "Migração",
            "Um script versionado que muda a estrutura do banco de dados (uma tabela ou coluna nova) do mesmo jeito em todas as máquinas.",
        ),
    },
    Term {
        id: "term-queue",
        en: (
            "Queue and dead-letter queue",
            "A queue holds work to run in the background; a dead-letter queue keeps the jobs that kept failing, so someone can look at them.",
        ),
        pt: (
            "Fila e fila de mensagens mortas",
            "Uma fila guarda trabalho para rodar em segundo plano; uma fila de mensagens mortas (dead-letter queue) guarda os jobs que continuaram falhando, para alguém examiná-los.",
        ),
    },
    Term {
        id: "term-scheduler",
        en: (
            "Scheduler and cron",
            "A scheduler runs a task at set times, such as every night at 2:00; cron is the classic Unix tool for this, and its way of writing those times.",
        ),
        pt: (
            "Agendador e cron",
            "Um agendador roda uma tarefa em horários definidos, como toda noite às 2h; o cron é a ferramenta clássica do Unix para isso, e o seu jeito de escrever esses horários.",
        ),
    },
    Term {
        id: "term-spa",
        en: (
            "SPA",
            "Single-page application: the browser downloads a JavaScript program that builds every page itself and talks to the server through an API.",
        ),
        pt: (
            "SPA",
            "Aplicação de página única: o navegador baixa um programa JavaScript que monta todas as páginas sozinho e conversa com o servidor por uma API.",
        ),
    },
    Term {
        id: "term-inertia",
        en: (
            "Inertia",
            "A library that lets server code hand pages to a React, Vue or Svelte interface without a separate API.",
        ),
        pt: (
            "Inertia",
            "Uma biblioteca que permite ao código do servidor entregar páginas a uma interface em React, Vue ou Svelte sem uma API separada.",
        ),
    },
    Term {
        id: "term-htmx",
        en: (
            "htmx and Alpine.js",
            "Two small JavaScript libraries driven by HTML attributes: htmx fetches HTML from the server and replaces part of the page; Alpine.js adds small interactions such as menus and toggles.",
        ),
        pt: (
            "htmx e Alpine.js",
            "Duas bibliotecas JavaScript pequenas, controladas por atributos HTML: o htmx busca HTML no servidor e troca uma parte da página; o Alpine.js adiciona pequenas interações, como menus que abrem e fecham.",
        ),
    },
    Term {
        id: "term-wasm",
        en: (
            "Wasm",
            "WebAssembly: a format that lets code compiled from languages such as Rust run inside the browser.",
        ),
        pt: (
            "Wasm",
            "WebAssembly: um formato que permite rodar no navegador código compilado de linguagens como Rust.",
        ),
    },
    Term {
        id: "term-sse",
        en: (
            "SSE and WebSockets",
            "Server-sent events: a connection the browser keeps open so the server can push updates, such as a new message, to the page. A WebSocket is a similar connection that carries messages both ways.",
        ),
        pt: (
            "SSE e WebSockets",
            "Server-sent events: uma conexão que o navegador mantém aberta para o servidor enviar atualizações à página, como uma mensagem nova. Um WebSocket é uma conexão parecida que leva mensagens nos dois sentidos.",
        ),
    },
    Term {
        id: "term-tokio",
        en: (
            "Tokio",
            "The Rust library that runs many network tasks at the same time (an asynchronous runtime); all four frameworks are built on it.",
        ),
        pt: (
            "Tokio",
            "A biblioteca Rust que roda muitas tarefas de rede ao mesmo tempo (um runtime assíncrono); os quatro frameworks são construídos sobre ela.",
        ),
    },
    Term {
        id: "term-rc",
        en: (
            "Release candidate",
            "A preview of the next version, published so people can test it before the final release; it can still change.",
        ),
        pt: (
            "Release candidate",
            "Uma prévia da próxima versão, publicada para as pessoas testarem antes da versão final; ela ainda pode mudar.",
        ),
    },
    Term {
        id: "term-semver",
        en: (
            "Breaking change and semver",
            "A breaking change is an update that makes you change your own code. Semantic Versioning (semver) announces one by raising the first number (2.0.0 after 1.x); before 1.0, any release may break.",
        ),
        pt: (
            "Mudança incompatível e semver",
            "Uma mudança incompatível (breaking change) é uma atualização que obriga você a mudar o seu próprio código. O Versionamento Semântico (semver) a anuncia aumentando o primeiro número (2.0.0 depois da 1.x); antes da 1.0, qualquer versão pode quebrar.",
        ),
    },
    Term {
        id: "term-msrv",
        en: (
            "MSRV",
            "Minimum supported Rust version: the oldest Rust compiler that can build the framework.",
        ),
        pt: (
            "MSRV",
            "Versão mínima suportada do Rust: o compilador Rust mais antigo que consegue compilar o framework.",
        ),
    },
    Term {
        id: "term-ci",
        en: (
            "CI",
            "Continuous integration: builds and tests that run automatically on every change to the code.",
        ),
        pt: (
            "CI",
            "Integração contínua: builds e testes que rodam automaticamente a cada mudança no código.",
        ),
    },
    Term {
        id: "term-vps",
        en: (
            "VPS",
            "Virtual private server: a rented virtual machine where you install and run your application yourself.",
        ),
        pt: (
            "VPS",
            "Servidor virtual privado: uma máquina virtual alugada onde você mesmo instala e roda a sua aplicação.",
        ),
    },
    Term {
        id: "term-proxy",
        en: (
            "Reverse proxy and HTTPS",
            "A reverse proxy (such as Caddy or nginx) receives visitors' requests in front of the application and passes them on; it usually handles HTTPS, the encrypted connection behind the browser's padlock.",
        ),
        pt: (
            "Proxy reverso e HTTPS",
            "Um proxy reverso (como o Caddy ou o nginx) recebe as requisições dos visitantes na frente da aplicação e as repassa; ele costuma cuidar do HTTPS, a conexão criptografada por trás do cadeado do navegador.",
        ),
    },
    Term {
        id: "term-openapi",
        en: (
            "OpenAPI",
            "A standard, machine-readable description of an HTTP API, from which documentation and client code can be generated.",
        ),
        pt: (
            "OpenAPI",
            "Uma descrição padrão de uma API HTTP, legível por máquinas, a partir da qual se pode gerar documentação e código de cliente.",
        ),
    },
    Term {
        id: "term-axum",
        en: (
            "Axum",
            "A small Rust web framework from the Tokio project. Rullst and Loco are built on it, and the Performance section uses it as the reference (1.00×).",
        ),
        pt: (
            "Axum",
            "Um framework web Rust pequeno, do projeto Tokio. O Rullst e o Loco são construídos sobre ele, e a seção Desempenho o usa como referência (1,00×).",
        ),
    },
];

/// The glossary section, in the page's language.
pub fn section(lang: Lang) -> Markup {
    let pt = lang.is_pt();
    let entries: Markup = TERMS
        .iter()
        .map(|term| {
            let (name, meaning) = if pt { term.pt } else { term.en };
            html! { <div id={term.id}><dt>{name}</dt><dd>{meaning}</dd></div> }
        })
        .collect();
    let (heading, intro) = if pt {
        (
            "Glossário",
            "Uma linha simples para cada palavra técnica desta página.",
        )
    } else {
        (
            "Glossary",
            "One plain line for each technical term on this page.",
        )
    };
    html! {
        <section id="glossary" aria-labelledby="glossary-heading">
            <h2 id="glossary-heading">{heading}</h2>
            <p>{intro}</p>
            <dl class="compare-glossary">{entries}</dl>
        </section>
    }
}
