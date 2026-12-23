//! Tests of which code the attribute reading of the image check leaves out.

use super::super::markdown_attributes::has_remote_attribute;
use super::without_plain_code;

#[test]
fn drops_the_content_of_plain_fences() {
    for (text, outside) in [
        ("```\na\n```", "```\n```"),
        ("```c++\na\n\nb\n```\nc", "```c++\n```\nc"),
        (
            "a\n\n````x-y_1.2#\na\n````  \nb",
            "a\n\n````x-y_1.2#\n````  \nb",
        ),
        ("```\n\n```\n`a`", "```\n```\n``"),
        ("```\na\n```\n\n```\nb\n```\n", "```\n```\n\n```\n```\n"),
        // Right after a line of text, a heading, a list item or a quote.
        ("a:\n```\nb\n```", "a:\n```\n```"),
        ("# a\n```b\nc\n\nd\n```", "# a\n```b\n```"),
        ("- [a](b)\n```\nc\n```", "- [a](b)\n```\n```"),
        ("```\na\n```\n```\nb\n```", "```\n```\n```\n```"),
        // After an HTML block that has ended.
        ("<div>\n\n```\na\n```", "<div>\n\n```\n```"),
        // After a formula that has ended, or a mark that opens none.
        ("$$\na\n$$ \n\n```\na\n```", "$$\na\n$$ \n\n```\n```"),
        ("$$ a $$ \n\n```\na\n```", "$$ a $$ \n\n```\n```"),
        ("a $$ b\n\n```\na\n```", "a $$ b\n\n```\n```"),
        ("<!-- a -->  \n\n```\na\n```", "<!-- a -->  \n\n```\n```"),
        // A label with a target that no quote opens an attribute in.
        ("```\n[a](b \"c\") d=e\n[a](b=c)\n\"=\n```", "```\n```"),
    ] {
        assert_eq!(without_plain_code(text), outside, "{text:?}");
    }
    for text in [
        // Not at the margin.
        " ```\na\n```",
        "> ```\na\n```",
        "- a\n\n  ```\n  a\n  ```",
        // In an HTML block, or one no renderer ends the same way.
        "<div>\n```\na\n```",
        "a\n- <div>\n```\na\n```",
        // In a definition.
        "a\n : b\n```\nc\n```",
        "<!--\n\n```\na\n```",
        "<!-- a --> b\n\n```\na\n```",
        "<!-->\n\n```\na\n```",
        "a\n> <!a\n\n```\na\n```",
        "<?a\n\n```\na\n```",
        "<pre>\n\n```\na\n```",
        "<script a>\n\n```\na\n```",
        "<style>\n\n```\na\n```",
        "<textarea>\n\n```\na\n```",
        // In a formula.
        "$$\n```\n$$\n\na\n\n```\n",
        "$$\n\n```\na\n```",
        "$$ a\n\n```\na\n```",
        "$$ a $$ b\n\n```\na\n```",
        "$$ a $$ b $$\n\n```\na\n```",
        "$$\na $$\n\n$$\n\n```\na\n```",
        "$$\n$$ a $$\n\n$$\n\n```\na\n```",
        "$$\n  $$\n\n```\na\n```",
        "  ```\n$$\n\n  ```\n\n```\na\n```",
        "a <b\n$$\n\n$$\n\n```\na\n```",
        // After a fence or a formula that holds no line.
        "```\n```\n\n```\na\n```",
        "```a\n```\n\n```\na\n```",
        "  ```\n  ```\n\n```\na\n```",
        "$$\n\n$$\n\n```\na\n```",
        // Another mark, or a name with other characters.
        "~~~\na\n~~~",
        "``\na\n``",
        "```a,b\nc\n```",
        "``` a\nc\n```",
        "```a \nc\n```",
        // No end on a line of its own, or another number of marks.
        "```\na",
        "```\na```\n```",
        "```\na\n```b",
        "```\na\n```\u{c}",
        "```\na\n``` \u{c}\nb\n",
        "~~~\na\n~~~\u{c}\n\n```\n~~~\na\n```",
        "```\na\n````",
        "````\na\n```\n````",
        "```a",
        // An open label, target, title or tag, or a backtick with no pair.
        "[a\n\n```\nb\n```",
        "[a](b\n```\nc\n```",
        "[a]: b\n```\nc\n```",
        "a <b\n```\nc\n```",
        "a `b\n```\nc\n```",
        // A quote and a `=` in a target.
        "```\n[a](b\"c=d)\n```",
        "```\nx[a](b)[a](b'c=d)\n```",
    ] {
        assert_eq!(without_plain_code(text), text);
    }
}

/// Where renderers can differ in the end of a fence that is not plain, none
/// after it is.
#[test]
fn a_plain_fence_stands_after_fences_that_ended() {
    let plain = "\n\n```\na\n```";
    for before in [
        "a",
        "1. a\n   ```js\n   b\n   ```",
        "> ```\n> a\n> ```",
        "  ~~~\n  a\n  ~~~ ",
        "a\n```js\nb\n```",
        "``a``",
        "``\n",
    ] {
        let text = format!("{before}{plain}");
        let outside = without_plain_code(&text);
        assert!(outside.ends_with("\n\n```\n```"), "{text:?}");
    }
    for before in [
        "> ```js\na\n```",
        "1. ```js\n```",
        "1. ```js\n   a\n   ```",
        // Where the first mark may stand in a block or a construct.
        "<br>\n```js\na\n\nb\n```",
        "[a](b\n```js\na\n```",
        "  ```js",
        "  ```\n  ~~~",
        "  ```\n  ```a",
        "  ```\n  ````",
        "> ```\n  ```",
        // Not a name for every renderer.
        "```a,b\nc\n```",
        "```a \nc\n```",
        "``` a\nc\n```",
        "```a b=\"c\"\nd\n```",
    ] {
        let text = format!("{before}{plain}");
        assert_eq!(without_plain_code(&text), text);
    }
}

#[test]
fn drops_the_content_of_simple_code_spans() {
    for (text, outside) in [
        ("`a` b `c`\n`d`", "`` b ``\n``"),
        ("``a``{b}", "````{b}"),
        ("é`é`é", "é``é"),
        ("[a](b) `c` (d `e`)", "[a](b) `` (d ``)"),
        ("[a](b(c)) `d`", "[a](b(c)) ``"),
        ("[a] b (c `d`", "[a] b (c ``"),
        ("[a]: b\n\n`c`", "[a]: b\n\n``"),
        ("<a> `b` {c} `d`", "<a> `` {c} ``"),
        ("{a <b\n\n`c`", "{a <b\n\n``"),
        ("| `a` | b |\n", "| `` | b |\n"),
        ("`a <b> c` `d`", "`` ``"),
        // After a tag or a target that ended.
        ("<a b=\"c>\" d='>'> `e`", "<a b=\"c>\" d='>'> ``"),
        ("[a](b \"c)\") `d`", "[a](b \"c)\") ``"),
        ("it's [a](b) `c` <d> `e`", "it's [a](b) `` <d> ``"),
        ("`a\n\n`b`", "`a\n\n``"),
        ("https://a.b `c`", "https://a.b ``"),
        // After a formula in another paragraph, or one `$`.
        ("$$ a $$\n\n$b `c`", "$$ a $$\n\n$b ``"),
        // With a `>`, where no line before starts with a tag.
        ("a <b>\n\n`c>`", "a <b>\n\n``"),
        ("<!-- a -->\n\n`b>`", "<!-- a -->\n\n``"),
        ("<b>\n\n`c`", "<b>\n\n``"),
        // After a label with no target, and no target further on.
        ("[a](b) [c] `d`", "[a](b) [c] ``"),
        ("[a] `b`\n\n[c](d) `e`", "[a] ``\n\n[c](d) ``"),
        ("[a](b) `c`\n[d](e) `f`", "[a](b) ``\n[d](e) ``"),
        ("`[a]`\n`b`\n[c](d)", "`[a]`\n``\n[c](d)"),
    ] {
        assert_eq!(without_plain_code(text), outside, "{text:?}");
    }
    for text in [
        "``",
        "`a",
        "`a``",
        "\\`a`",
        "\\`a` b `c`",
        // No text after a backtick whose pair is not next on its line.
        "`a\nb` `c`",
        "`` a ` b `` `c`",
        "# a `b\n`c` d`",
        "    a `b\n`c` d`",
        // Over a `|`, which may end a cell, or a `<` with no end.
        "| `a | b` |\n",
        "| a |\n|---|\n| `b | c` | `d` |",
        "`a <b` `c`",
        "`a <b> <c` `d`",
        "`<a b=\"<c>` `d`",
        // Over the start of a target.
        "`[a](` `b`",
        // After a backtick in a target, a title, a tag or an address.
        "[a](b`) `)` `c`",
        "[a](b \"`\") `)` `c`",
        "[a](b \")`\") `)` `c`",
        "[a](b\\)`) `)` `c`",
        "<a b=\"`\">c</a> `>` `d`",
        "<a b=\">`\">c</a> `>` `d`",
        "a <b\\>`> `>` `c`",
        "<http://a.b/`> `>` `c`",
        "https://a.b/`c`d` `e`",
        "www.a.b`c`d` `e`",
        // In a comment, which may hold a `>`.
        "a <!-- > `b` -->",
        "a <?b > `c` ?>",
        // After the mark of a formula, which may hold a backtick.
        "a $$`$$ `b`",
        "$$\na\n$$\n`b`",
        // Over a `>` in an HTML block, which may end there.
        "<b>\n\n`c>` `d`",
        "- <b>\n\na\n\n`c>` `d`",
        "<!-- a\n\n`b>` `c`",
        // In a label, a target, a definition, a list or a tag.
        "[a `b`](c)",
        "[a\n\n`b`",
        "[a](b `c`)",
        "[a](b (c) `d`)",
        "[a]\n(b `c`)",
        "[a]\n\n(b `c`)",
        "[a]: b\n`c`",
        "{a `b`}",
        "{a\\} `b`}",
        "<a `b`",
        // Between any `[` and a target.
        "[a] `b` [c](d)",
        "`[a` `b` ](c)",
        "`[a`\n`b`\n](c)",
        "x y\n\nx y z\n\n`[a` `b` ](c)",
        "`[a] [b`\nc\n`d`\n](e)",
        // With a bracket, or in the link of an address.
        "`a]`",
        "`[a`",
        "https://a.b`c`",
        // On a line whose text goes into an attribute.
        "```a `b`",
        "- .. a:: `b`",
        ":a: `b`",
        "`a` | b\n---|---",
    ] {
        assert_eq!(without_plain_code(text), text);
    }
}

#[test]
fn judges_a_construct_around_code_as_before() {
    for (text, loads) in [
        ("[a](l) `onload=x`", false),
        ("[a](l):\n```\nonload=x\n```", false),
        ("[a](l):\n<b>\n```\nonload=x\n```", true),
        ("| a |\n|---|\n| `[b](l) | c {onload=x} | d` |", true),
        ("[a](l) b `onload=x` [c](l)", false),
        ("[a](l) [b `onload=x` [c](l)", true),
        ("[a](l)\n\n```\nonload=x\n```", false),
        ("```js onload=x\na\n```", true),
        ("```js\" onload=x\na\n```", true),
        ("[a](l) `b` onload=x", true),
        ("`b`{onload=x}", true),
        ("`{onload=x}`", false),
        ("[a](l `onload=x`)", true),
        ("[a](l) ```onload=x\n```", true),
        // A value a construct leaves open takes in the code after it.
        ("[a](l\" x=') `b' onload=x`", true),
        ("[a](l\" x=')\n\n```\nb' onload=x\n```", true),
        ("[a](l\" x=')\n\n```\nb' src=l\n```", false),
    ] {
        assert_eq!(has_remote_attribute(text), loads, "{text:?}");
    }
}

/// Code answers in English and Portuguese, most with a link.
#[test]
fn ordinary_code_answers_are_accepted() {
    const ANSWERS: [&str; 16] = [
        "See the [docs](https://react.dev/reference/react/useEffect#:~:text=is%20a):\n\n```jsx\nuseEffect(() => {\n  window.onresize = () => setW(innerWidth);\n}, [setW]);\n\nreturn <div onClick={() => setOpen(!open)} style={{ background: \"url(/a.png)\" }} />;\n```",
        "```tsx\nconst [grid, setGrid] = useState([[0, 1], [2, 3]]);\nreturn grid.map((row, r) => row.map((cell, c) => (\n  <button key={c} onClick={() => handlers[r](c, grid[r][c])}>{cell}</button>\n)));\n```\n\nLeia o [tutorial](https://react.dev/learn).",
        "1. Leia o [guia](https://pt-br.react.dev/learn).\n2. Troque `onclick=\"salvar()\"` por `onClick={salvar}`.\n3. Remova `style=\"background: url(fundo.png)\"`.",
        "[Vue](https://vuejs.org/guide) has a shorthand: `@click=\"save\"` is the same as `v-on:click=\"save\"`, and `:src=\"url\"` as `v-bind:src=\"url\"`.",
        "```vue\n<li v-for=\"item in items\" :key=\"item.id\" @click=\"$emit('pick', item)\">{{ item.name }}</li>\n<img :src=\"items[0].url\" :alt=\"items[0].name\">\n```\n\n`:key` ajuda o Vue a reaproveitar elementos.",
        "Svelte 5 uses `onclick={handler}` ([docs](https://svelte.dev/docs)):\n\n```svelte\n<button onclick={() => count++}>clicks: {count}</button>\n{#each items as item}\n  <p style=\"background: {item.color}\">{item.name}</p>\n{/each}\n```",
        "Use `[src]=\"photo\"` for a property and `(click)=\"save()\"` for an event, as the [guide](https://angular.dev/guide/templates) shows.",
        "```ts\n@Component({\n  template: `<img [src]=\"photo\" (error)=\"trocar()\"><a onclick=\"ir()\">{{ texto }}</a>`,\n})\nexport class Botao {}\n```",
        "```jinja\n{% for item in items %}\n  <li style=\"background-image: url({{ url_for('static', filename=item.image) }})\">{{ item.name }}</li>\n{% endfor %}\n```\n\nVeja a [documentação](https://flask.palletsprojects.com/).",
        "```rust\nhtml! {\n    button hx-post={ \"/items/\" (id) } onclick=\"this.disabled = true\" { \"Add\" }\n    li style={ \"background:url(\" (item.image) \")\" } { (item.name) }\n}\n```",
        "No Maud, as partes ficam entre chaves: `button hx-post={ \"/u/\" (id) } { \"Ir\" }`. Veja o [livro](https://maud.lambda.xyz/).",
        "```python\nsrc = a[::2]\nonset = a[-1]\nhandlers[\"load\"](src=a[0], onload=print)\n```\n\n`a[start:stop]` leaves out `stop`; see the [tutorial](https://docs.python.org/3/tutorial/).",
        "Pass a function: `shutil.rmtree(path, onerror=remove)`. Since 3.12 use `onexc` ([docs](https://docs.python.org/3/library/shutil.html)).",
        "```rust\n#[derive(Debug)]\n#[doc(html_logo_url = \"https://example.com/logo.png\")]\npub struct Config {\n    #[serde(rename = \"src\")]\n    pub src: String,\n}\n\nlet poster = map[\"poster\"](src);\n```",
        "O atributo `#[instrument(fields(src = %self.src))]` registra a chamada ([docs](https://docs.rs/tracing)).",
        "| Event | Example |\n|---|---|\n| click | `onclick=\"f()\"` |\n| load | `onload=\"a || b\"` |\n\nFrom the [reference](https://developer.mozilla.org/) (such as `onclick=\"f()\"`).",
    ];
    for answer in ANSWERS {
        assert!(!has_remote_attribute(&answer.to_lowercase()), "{answer}");
    }
}
