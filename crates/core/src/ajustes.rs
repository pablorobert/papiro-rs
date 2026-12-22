//! Contornos para limitações do fulgur, aplicados no HTML antes da conversão.

use std::path::Path;

/// Aplica todos os contornos. `pasta_base` é de onde sai o CSS externo.
pub fn aplicar(html: &str, pasta_base: &Path) -> String {
    let html = embutir_css(html, pasta_base);
    let html = esconder_running(&html);
    let html = aplicar_text_indent(&html);
    alinhar_caixas_de_margem(&html)
}

/// Troca `<link rel="stylesheet">` local por `<style>`, para os outros contornos alcançarem o CSS.
///
/// Na dúvida o `<link>` fica como está, e o fulgur o carrega sem os contornos: arquivo ausente ou
/// fora da pasta, `media`, `@import`, ou `url()` relativa a uma subpasta.
fn embutir_css(html: &str, pasta_base: &Path) -> String {
    let minusculo = html.to_ascii_lowercase();
    let mut saida = String::with_capacity(html.len());
    let mut copiado = 0;
    let mut pos = 0;

    while let Some(i) = minusculo[pos..].find("<link") {
        let inicio = pos + i;
        let Some(tamanho) = minusculo[inicio..].find('>') else {
            break;
        };
        let fim = inicio + tamanho + 1;
        if let Some(css) = css_do_link(&html[inicio..fim], pasta_base) {
            saida.push_str(&html[copiado..inicio]);
            saida.push_str("<style>");
            saida.push_str(&css);
            saida.push_str("</style>");
            copiado = fim;
        }
        pos = fim;
    }

    saida.push_str(&html[copiado..]);
    saida
}

/// Conteúdo do CSS apontado por uma tag `<link>`, se for seguro embutir.
fn css_do_link(tag: &str, pasta_base: &Path) -> Option<String> {
    let minusculo = tag.to_ascii_lowercase();
    let atributo =
        |nome| proximo_atributo(&minusculo, 0, nome).map(|(inicio, fim)| tag[inicio..fim].trim());

    if !atributo("rel")?.eq_ignore_ascii_case("stylesheet") || atributo("media").is_some() {
        return None;
    }
    let href = atributo("href")?;
    let base = pasta_base.canonicalize().ok()?;
    let caminho = base.join(href).canonicalize().ok()?;
    if !caminho.starts_with(&base) {
        return None;
    }

    let css = std::fs::read_to_string(&caminho).ok()?;
    let minusculo = css.to_ascii_lowercase();
    let url_de_subpasta = caminho.parent() != Some(&base) && minusculo.contains("url(");
    if url_de_subpasta || minusculo.contains("@import") || minusculo.contains("</style") {
        return None;
    }
    Some(css.trim_start_matches('\u{feff}').to_owned())
}

/// Caixas de margem do `@page` com o alinhamento padrão da especificação (CSS Paged Media 3).
const CAIXAS_DE_MARGEM: [(&str, &str, &str); 16] = [
    ("@top-left-corner", "right", "middle"),
    ("@top-left", "left", "middle"),
    ("@top-center", "center", "middle"),
    ("@top-right", "right", "middle"),
    ("@top-right-corner", "left", "middle"),
    ("@left-top", "center", "top"),
    ("@left-middle", "center", "middle"),
    ("@left-bottom", "center", "bottom"),
    ("@right-top", "center", "top"),
    ("@right-middle", "center", "middle"),
    ("@right-bottom", "center", "bottom"),
    ("@bottom-left-corner", "right", "middle"),
    ("@bottom-left", "left", "middle"),
    ("@bottom-center", "center", "middle"),
    ("@bottom-right", "right", "middle"),
    ("@bottom-right-corner", "left", "middle"),
];

/// Alinha cabeçalho e rodapé, que o fulgur sempre desenha no canto superior esquerdo da caixa.
///
/// As declarações entram antes das do autor, que continuam valendo por cima. O fulgur monta cada
/// caixa como um documento do tamanho dela, por isso `100vh` é a altura da caixa.
fn alinhar_caixas_de_margem(html: &str) -> String {
    let minusculo = html.to_ascii_lowercase();
    let mut insercoes = Vec::new();
    let mut pos = 0;

    while let Some((inicio, fim)) = proximo_style(&minusculo, pos) {
        let css = &minusculo[..fim];
        for (nome, horizontal, vertical) in CAIXAS_DE_MARGEM {
            for (i, _) in css[inicio..].match_indices(nome) {
                let depois = inicio + i + nome.len();
                let Some(bloco) = css[depois..].trim_start().strip_prefix('{') else {
                    continue;
                };
                let bloco_inicio = fim - bloco.len();
                let bloco_fim = bloco.find('}').map_or(fim, |f| bloco_inicio + f);
                let vertical = declaracoes(&css[..bloco_fim], bloco_inicio, "vertical-align")
                    .last()
                    .map_or(vertical, |&(v, f)| css[v..f].trim());
                let deslocamento = match vertical {
                    "middle" => " position: relative; top: 50vh; transform: translateY(-50%);",
                    "bottom" => " position: relative; top: 100vh; transform: translateY(-100%);",
                    _ => "",
                };
                insercoes.push((
                    bloco_inicio,
                    format!(" text-align: {horizontal};{deslocamento}"),
                ));
            }
        }
        pos = fim;
    }
    inserir(html, insercoes)
}

/// Copia `html` com cada texto inserido na sua posição.
fn inserir(html: &str, mut insercoes: Vec<(usize, String)>) -> String {
    insercoes.sort_by_key(|(pos, _)| *pos);
    let mut saida = String::with_capacity(html.len());
    let mut copiado = 0;
    for (pos, texto) in insercoes {
        saida.push_str(&html[copiado..pos]);
        saida.push_str(&texto);
        copiado = pos;
    }
    saida.push_str(&html[copiado..]);
    saida
}

/// Esconde do corpo os elementos `position: running()` declarados em `<style>`.
///
/// Em CSS de `<link>` o fulgur já troca `running()` por `display: none`; em `<style>` não, e o
/// elemento sai no cabeçalho da página e também no corpo. Aqui a declaração é mantida, porque o
/// fulgur precisa dela para montar o cabeçalho, e o `display: none` entra logo em seguida.
fn esconder_running(html: &str) -> String {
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
/// Dois casos ficam sem recuo, como já saíam: bloco com `::before` próprio, cujo texto o motor não
/// desenharia em `inline-block`, e bloco que herda o recuo através de flex ou grid, onde o
/// espaçador viraria um item a mais.
fn aplicar_text_indent(html: &str) -> String {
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
    inserir(html, insercoes)
}

/// Intervalos de CSS do documento: conteúdo de cada `<style>` e de cada atributo `style`.
fn trechos_css(html: &str) -> Vec<(usize, usize)> {
    let mut trechos = Vec::new();
    let mut pos = 0;
    loop {
        let style = proximo_style(html, pos);
        let limite = style.map_or(html.len(), |(inicio, _)| inicio);
        while let Some((inicio, fim)) = proximo_atributo(&html[..limite], pos, "style") {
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

/// Intervalo do valor, entre aspas, do próximo atributo `nome` dentro de uma tag.
fn proximo_atributo(html: &str, mut pos: usize, nome: &str) -> Option<(usize, usize)> {
    loop {
        let inicio_nome = pos + html[pos..].find(nome)?;
        pos = inicio_nome + nome.len();
        let antes = &html[..inicio_nome];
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
    fn embute_so_css_local_simples() {
        let pasta = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../exemplos/nave");
        let css = std::fs::read_to_string(pasta.join("estilo.css")).unwrap();

        assert_eq!(
            embutir_css("é<LINK href='estilo.css' rel=\"stylesheet\"/>fim", &pasta),
            format!("é<style>{css}</style>fim")
        );
        for html in [
            "<link rel=\"stylesheet\" href=\"nao-existe.css\">",
            "<link rel=\"stylesheet\" href=\"../../Cargo.toml\">",
            "<link rel=\"stylesheet\" href=\"https://exemplo.com/a.css\">",
            "<link rel=\"stylesheet\" href=\"estilo.css\" media=\"screen\">",
            "<link rel=\"icon\" href=\"estilo.css\">",
            "<link rel=\"stylesheet\" href=\"estilo.css\"",
        ] {
            assert_eq!(embutir_css(html, &pasta), html);
        }
    }

    #[test]
    fn caixa_de_margem_ganha_alinhamento_padrao() {
        assert_eq!(
            alinhar_caixas_de_margem(
                "<style>@page{@Top-Left-Corner{content:\"é\"}\
                 @bottom-right {vertical-align: bottom;content:\"b\"}\
                 @left-top{content:\"c\"}}</style><p>@top-left{}</p>"
            ),
            "<style>@page{@Top-Left-Corner{ text-align: right; position: relative; top: 50vh; \
             transform: translateY(-50%);content:\"é\"}\
             @bottom-right { text-align: right; position: relative; top: 100vh; \
             transform: translateY(-100%);vertical-align: bottom;content:\"b\"}\
             @left-top{ text-align: center;content:\"c\"}}</style><p>@top-left{}</p>"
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
