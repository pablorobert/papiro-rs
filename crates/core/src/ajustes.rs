//! Contornos para limitações do fulgur, aplicados no HTML antes da conversão.

/// Esconde do corpo os elementos `position: running()` declarados em `<style>`.
///
/// Em CSS de `<link>` o fulgur já troca `running()` por `display: none`; em `<style>` não, e o
/// elemento sai no cabeçalho da página e também no corpo. Aqui a declaração é mantida, porque o
/// fulgur precisa dela para montar o cabeçalho, e o `display: none` entra logo em seguida.
pub fn esconder_running(html: &str) -> String {
    // Só minúsculas ASCII: preserva os índices de byte do original.
    let minusculo = html.to_ascii_lowercase();
    let mut saida = String::with_capacity(html.len());
    let mut pos = 0;

    while let Some((inicio, fim)) = proximo_style(&minusculo, pos) {
        saida.push_str(&html[pos..inicio]);
        let mut copiado = inicio;
        while let Some(depois) = fim_da_declaracao_running(&minusculo[..fim], copiado) {
            saida.push_str(&html[copiado..depois]);
            saida.push_str("; display: none");
            copiado = depois;
        }
        saida.push_str(&html[copiado..fim]);
        pos = fim;
    }

    saida.push_str(&html[pos..]);
    saida
}

/// Espaçador no início do bloco. A margem aceita `%` e valor negativo, e herda por variável.
const ESTILO_RECUO: &str = "<style>\
    :where(p, div, li, td, th, dt, dd, h1, h2, h3, h4, h5, h6, blockquote, address, article, \
    section, main, header, footer, caption, figcaption, pre)::before \
    { content: \"\"; display: var(--recuo-display, none); margin-left: var(--recuo, 0) }\
    </style>";

/// Simula `text-indent`, que o fulgur ignora, com um `::before` vazio de margem igual ao recuo.
///
/// Vale para `<style>` e atributo `style`; CSS de `<link>` não passa por aqui. Dois casos ficam
/// sem recuo, como já saíam: bloco com `::before` próprio, cujo texto o motor não desenharia em
/// `inline-block`, e bloco que herda o recuo através de flex ou grid, onde o espaçador viraria
/// um item a mais.
pub fn aplicar_text_indent(html: &str) -> String {
    let minusculo = html.to_ascii_lowercase();
    let mut insercoes = Vec::new();
    let mut tem_recuo = false;

    for (inicio, fim) in trechos_css(&minusculo) {
        let css = &minusculo[..fim];
        for (valor, depois) in declaracoes(css, inicio, "text-indent") {
            let recuo = html[valor..depois].trim();
            insercoes.push((
                depois,
                format!("; --recuo: {recuo}; --recuo-display: inline-block"),
            ));
            tem_recuo = true;
        }
        for (valor, depois) in declaracoes(css, inicio, "display") {
            if css[valor..depois].contains("flex") || css[valor..depois].contains("grid") {
                insercoes.push((depois, "; --recuo-display: none".to_owned()));
            }
        }
        for (i, nome) in css[inicio..].match_indices(":before") {
            let seletor = inicio + i + nome.len();
            if let Some(chave) = css[seletor..].find('{') {
                let bloco = seletor + chave + 1;
                insercoes.push((bloco, " --recuo-display: inline;".to_owned()));
            }
        }
    }
    if !tem_recuo {
        return html.to_owned();
    }

    let fim_do_head = minusculo.find("</head").unwrap_or(html.len());
    insercoes.push((fim_do_head, ESTILO_RECUO.to_owned()));
    insercoes.sort_by_key(|(pos, _)| *pos);

    let mut saida = String::with_capacity(html.len() + ESTILO_RECUO.len());
    let mut copiado = 0;
    for (pos, texto) in insercoes {
        saida.push_str(&html[copiado..pos]);
        saida.push_str(&texto);
        copiado = pos;
    }
    saida.push_str(&html[copiado..]);
    saida
}

/// Intervalos de CSS do documento: conteúdo de cada `<style>` e de cada atributo `style`.
fn trechos_css(html: &str) -> Vec<(usize, usize)> {
    let mut trechos = Vec::new();
    let mut pos = 0;
    loop {
        let style = proximo_style(html, pos);
        let limite = style.map_or(html.len(), |(inicio, _)| inicio);
        while let Some((inicio, fim)) = proximo_atributo_style(&html[..limite], pos) {
            trechos.push((inicio, fim));
            pos = fim;
        }
        let Some((inicio, fim)) = style else {
            return trechos;
        };
        trechos.push((inicio, fim));
        pos = fim;
    }
}

/// Intervalo do valor do próximo atributo `style="..."` dentro de uma tag.
fn proximo_atributo_style(html: &str, mut pos: usize) -> Option<(usize, usize)> {
    loop {
        let nome = pos + html[pos..].find("style")?;
        pos = nome + "style".len();
        let antes = &html[..nome];
        let dentro_de_tag = antes.ends_with(|c: char| c.is_ascii_whitespace())
            && antes
                .rfind(['<', '>'])
                .is_some_and(|i| antes[i..].starts_with('<'));
        let Some(valor) = html[pos..].trim_start().strip_prefix('=') else {
            continue;
        };
        let valor = valor.trim_start();
        let Some(aspas) = valor.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
            continue;
        };
        if dentro_de_tag {
            let inicio = html.len() - valor.len() + 1;
            return Some((inicio, inicio + html[inicio..].find(aspas)?));
        }
    }
}

/// Intervalos dos valores de `propriedade` a partir de `pos`, sem o `;` ou `}` final.
fn declaracoes(css: &str, pos: usize, propriedade: &str) -> Vec<(usize, usize)> {
    css[pos..]
        .match_indices(propriedade)
        .filter_map(|(i, _)| {
            let nome = pos + i;
            // Evita casar com o fim de outro nome, como `--meu-display`.
            if css[pos..nome].ends_with(|c: char| c == '-' || c == '_' || c.is_alphanumeric()) {
                return None;
            }
            let valor = css[nome + propriedade.len()..]
                .trim_start()
                .strip_prefix(':')?;
            let inicio = css.len() - valor.len();
            let tamanho = valor.find([';', '}']).unwrap_or(valor.len());
            Some((inicio, inicio + tamanho))
        })
        .collect()
}

/// Intervalo do conteúdo do próximo `<style>`.
fn proximo_style(html: &str, mut pos: usize) -> Option<(usize, usize)> {
    loop {
        let nome = pos + html[pos..].find("<style")? + "<style".len();
        if html[nome..].starts_with(|c: char| c == '>' || c.is_ascii_whitespace()) {
            let inicio = nome + html[nome..].find('>')? + 1;
            let fim = inicio + html[inicio..].find("</style")?;
            return Some((inicio, fim));
        }
        pos = nome;
    }
}

/// Posição logo após o próximo `position: running(nome)`, incluindo `!important`.
fn fim_da_declaracao_running(css: &str, mut pos: usize) -> Option<usize> {
    loop {
        pos += css[pos..].find("position")? + "position".len();
        let Some(valor) = css[pos..].trim_start().strip_prefix(':') else {
            continue;
        };
        let Some(argumento) = valor.trim_start().strip_prefix("running(") else {
            continue;
        };
        let resto = &argumento[argumento.find(')')? + 1..];
        let resto = resto
            .trim_start()
            .strip_prefix("!important")
            .unwrap_or(resto);
        return Some(css.len() - resto.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acrescenta_display_none_so_dentro_de_style() {
        assert_eq!(
            esconder_running(
                "<p>position: running(a)</p>\
                 <STYLE type=\"text/css\">.é { Position : Running(topo); color: red }\
                 .b{position:running(b) !important}.c{position:fixed}</STYLE>\
                 <p>position: running(z)</p>"
            ),
            "<p>position: running(a)</p>\
             <STYLE type=\"text/css\">.é { Position : Running(topo); display: none; color: red }\
             .b{position:running(b) !important; display: none}.c{position:fixed}</STYLE>\
             <p>position: running(z)</p>"
        );
    }

    #[test]
    fn text_indent_vira_variavel_em_style_e_atributo() {
        assert_eq!(
            aplicar_text_indent(
                "<head><STYLE>.é{Text-Indent: 3EM}.f{display:flex;color:red}\
                 .s::before{content:\"§\"}</STYLE></head>\
                 <p style='text-indent:-1em; color:red'>style=\"text-indent: 9em\"</p>"
            ),
            format!(
                "<head><STYLE>.é{{Text-Indent: 3EM; --recuo: 3EM; --recuo-display: inline-block}}\
                 .f{{display:flex; --recuo-display: none;color:red}}\
                 .s::before{{ --recuo-display: inline;content:\"§\"}}</STYLE>{ESTILO_RECUO}</head>\
                 <p style='text-indent:-1em; --recuo: -1em; --recuo-display: inline-block; \
                 color:red'>style=\"text-indent: 9em\"</p>"
            )
        );
    }

    #[test]
    fn mantem_html_sem_text_indent_ou_malformado() {
        for html in [
            "",
            "<p>text-indent: 3em</p>",
            "<style>.a{display:flex}.b::before{content:\"x\"}</style>",
            "<style>.a{--meu-text-indent: 3em}</style>",
            "<style>.a{text-indent: 3em",
            "<p style=\"text-indent: 3em",
            "<p style=text-indent:3em>",
        ] {
            assert_eq!(aplicar_text_indent(html), html);
        }
    }

    #[test]
    fn mantem_html_sem_running_ou_malformado() {
        for html in [
            "",
            "<p>oi</p>",
            "<style>p{color:red}</style>",
            "<style>.a{position: running(",
            "<style>.a{position: running(</style>",
            "<styled>position: running(a)</styled>",
        ] {
            assert_eq!(esconder_running(html), html);
        }
    }
}
