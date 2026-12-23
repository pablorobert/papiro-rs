//! Contornos para limitações do fulgur, aplicados no HTML antes da conversão.

use std::path::Path;

/// Aplica todos os contornos. `pasta_base` é de onde sai o CSS externo.
pub fn aplicar(html: &str, pasta_base: &Path) -> String {
    let html = embutir_css(html, pasta_base);
    let html = esconder_running(&html);
    let html = aplicar_text_indent(&html);
    let html = aplicar_border_collapse(&html);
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

/// Lados na ordem dos atalhos do CSS.
const LADOS: [&str; 4] = ["top", "right", "bottom", "left"];

/// Valores iniciais. Vêm antes do CSS do autor e com especificidade zero, para ele prevalecer.
const ESTILO_COLAPSO_INICIAL: &str = "<style>\
    :where(table) { --colapso: 0 }\
    :where(table, td, th) { --borda-top: 0px; --borda-right: 0px; --borda-bottom: 0px; \
    --borda-left: 0px }\
    </style>";

/// Sobreposição das células. `!important` porque margem não se aplica a célula de tabela no CSS,
/// então nenhuma margem do autor deve valer aqui.
const ESTILO_COLAPSO: &str = "<style>\
    :where(table) { --mesa-top: var(--borda-top); --mesa-right: var(--borda-right); \
    --mesa-bottom: var(--borda-bottom); --mesa-left: var(--borda-left) }\
    :where(td, th) { \
    margin-top: calc(var(--colapso, 0) * -1 * var(--borda-top)) !important; \
    margin-left: calc(var(--colapso, 0) * -1 * var(--borda-left)) !important }\
    :where(table > thead > tr:first-child > *, table > tbody:first-of-type > tr:first-child > *) { \
    margin-top: calc(var(--colapso, 0) * -1 * min(var(--borda-top), var(--mesa-top))) !important }\
    :where(table > thead ~ tbody > tr > *) { \
    margin-top: calc(var(--colapso, 0) * -1 * var(--borda-top)) !important }\
    :where(table > thead + tbody > tr:first-child > *) { margin-top: 0 !important }\
    :where(table > thead > tr > *) { \
    --descida: min(1px, var(--borda-top), var(--borda-bottom)); \
    transform: translateY(calc(var(--colapso, 0) * var(--descida))) }\
    :where(table > thead > tr:first-child > *) { \
    margin-top: calc(var(--colapso, 0) * -1 * (var(--descida) + \
    min(var(--borda-top), var(--mesa-top)))) !important }\
    :where(table > * > tr > :first-child) { \
    margin-left: calc(var(--colapso, 0) * -1 * min(var(--borda-left), var(--mesa-left))) !important }\
    :where(table > * > tr > :last-child) { \
    margin-right: calc(var(--colapso, 0) * -1 * min(var(--borda-right), var(--mesa-right))) \
    !important }\
    :where(table > :last-child > tr:last-child > *) { \
    margin-bottom: calc(var(--colapso, 0) * -1 * min(var(--borda-bottom), var(--mesa-bottom))) \
    !important }\
    </style>";

/// Simula `border-collapse: collapse`, que o fulgur ignora, sobrepondo as bordas vizinhas.
///
/// Cada célula recua, por margem negativa, a largura da própria borda superior e esquerda. Assim a
/// linha comum fica com a largura da borda mais grossa. A cor, em caso de conflito, é a da célula
/// de baixo ou da direita, sem a precedência completa da especificação.
///
/// Entre `<thead>` e corpo a margem não serve: ao paginar, o fulgur empurra o corpo para baixo da
/// caixa do cabeçalho. Ali o cabeçalho é que desce, por `transform`, no máximo 1px, porque o fundo
/// das células do corpo é pintado por cima e apagaria uma linha mais grossa. Grade de borda maior
/// que 1px sai, só nessa linha, mais grossa que o devido.
///
/// Continua com linha dupla a borda cuja largura não está escrita: `border-style` sem largura, ou
/// largura vinda de `var()`.
fn aplicar_border_collapse(html: &str) -> String {
    let minusculo = html.to_ascii_lowercase();
    let mut insercoes = Vec::new();
    let mut tem_colapso = false;

    for (inicio, fim) in trechos_css(&minusculo) {
        let css = &minusculo[..fim];
        let mut variavel = |fim_do_valor: usize, nome: &str, valor: &str, importante: &str| {
            insercoes.push((fim_do_valor, format!("; --{nome}: {valor}{importante}")));
        };

        for (valor, depois) in declaracoes(css, inicio, "border-collapse") {
            let (valor, importante) = separar_important(&css[valor..depois]);
            let colapsa = valor == "collapse";
            tem_colapso |= colapsa;
            let numero = if colapsa { "1" } else { "0" };
            variavel(depois, "colapso", numero, importante);
        }

        for (valor, depois) in declaracoes(css, inicio, "border") {
            let (valor, importante) = separar_important(&css[valor..depois]);
            let largura = largura_do_atalho(valor);
            for lado in LADOS {
                variavel(depois, &format!("borda-{lado}"), &largura, importante);
            }
        }
        for lado in LADOS {
            for (valor, depois) in declaracoes(css, inicio, &format!("border-{lado}")) {
                let (valor, importante) = separar_important(&css[valor..depois]);
                let largura = largura_do_atalho(valor);
                variavel(depois, &format!("borda-{lado}"), &largura, importante);
            }
            for (valor, depois) in declaracoes(css, inicio, &format!("border-{lado}-width")) {
                let (valor, importante) = separar_important(&css[valor..depois]);
                let largura = largura_em_px(valor).unwrap_or_else(|| "0px".to_owned());
                variavel(depois, &format!("borda-{lado}"), &largura, importante);
            }
            for (valor, depois) in declaracoes(css, inicio, &format!("border-{lado}-style")) {
                let (valor, importante) = separar_important(&css[valor..depois]);
                if sem_borda(valor) {
                    variavel(depois, &format!("borda-{lado}"), "0px", importante);
                }
            }
        }
        for (valor, depois) in declaracoes(css, inicio, "border-width") {
            let (valor, importante) = separar_important(&css[valor..depois]);
            for (lado, valor) in LADOS.iter().zip(quatro_lados(valor)) {
                let largura = largura_em_px(valor).unwrap_or_else(|| "0px".to_owned());
                variavel(depois, &format!("borda-{lado}"), &largura, importante);
            }
        }
        for (valor, depois) in declaracoes(css, inicio, "border-style") {
            let (valor, importante) = separar_important(&css[valor..depois]);
            for (lado, valor) in LADOS.iter().zip(quatro_lados(valor)) {
                if sem_borda(valor) {
                    variavel(depois, &format!("borda-{lado}"), "0px", importante);
                }
            }
        }
    }
    if !tem_colapso {
        return html.to_owned();
    }

    let fim_do_head = minusculo.find("</head").unwrap_or(html.len());
    let primeiro_style = proximo_style(&minusculo, 0)
        .and_then(|(inicio, _)| minusculo[..inicio].rfind("<style"))
        .unwrap_or(fim_do_head)
        .min(fim_do_head);
    insercoes.push((primeiro_style, ESTILO_COLAPSO_INICIAL.to_owned()));
    insercoes.push((fim_do_head, ESTILO_COLAPSO.to_owned()));
    inserir(html, insercoes)
}

/// Separa o valor do `!important`, devolvido já com o espaço para ser reaproveitado.
fn separar_important(valor: &str) -> (&str, &'static str) {
    match valor.trim().split_once('!') {
        Some((valor, _)) => (valor.trim(), " !important"),
        None => (valor.trim(), ""),
    }
}

fn sem_borda(estilo: &str) -> bool {
    matches!(estilo, "none" | "hidden")
}

/// Largura em `border: 1px solid red` e semelhantes.
fn largura_do_atalho(valor: &str) -> String {
    let partes = partes_do_valor(valor);
    let visivel = partes.iter().any(|p| {
        matches!(
            *p,
            "solid" | "dashed" | "dotted" | "double" | "groove" | "ridge" | "inset" | "outset"
        )
    });
    if !visivel {
        return "0px".to_owned();
    }
    let largura = partes.iter().find_map(|p| largura_em_px(p));
    // Com `var()` a largura pode estar na variável, então não dá para supor o padrão `medium`.
    largura.unwrap_or_else(|| if valor.contains("var(") { "0px" } else { "3px" }.to_owned())
}

/// Largura como o motor a calcula: px inteiro para baixo, no mínimo 1 se não for zero.
fn largura_em_px(valor: &str) -> Option<String> {
    match valor {
        "thin" => return Some("1px".to_owned()),
        "medium" => return Some("3px".to_owned()),
        "thick" => return Some("5px".to_owned()),
        _ => {}
    }
    let numero = valor
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .map_or(valor, |i| &valor[..i]);
    if numero.parse::<f32>().ok()? == 0.0 {
        return Some("0px".to_owned());
    }
    Some(format!("max(1px, round(down, {valor}, 1px))"))
}

/// Expande um atalho de 1 a 4 valores para cima, direita, baixo e esquerda.
fn quatro_lados(valor: &str) -> [&str; 4] {
    match partes_do_valor(valor)[..] {
        [a] => [a; 4],
        [a, b] => [a, b, a, b],
        [a, b, c] => [a, b, c, b],
        [a, b, c, d] => [a, b, c, d],
        _ => [""; 4],
    }
}

/// Divide o valor nos espaços que estão fora de parênteses.
fn partes_do_valor(valor: &str) -> Vec<&str> {
    let mut nivel = 0usize;
    valor
        .split(|c: char| {
            match c {
                '(' => nivel += 1,
                ')' => nivel = nivel.saturating_sub(1),
                _ => {}
            }
            nivel == 0 && c.is_ascii_whitespace()
        })
        .filter(|p| !p.is_empty())
        .collect()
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
    fn border_collapse_vira_variaveis_em_style_e_atributo() {
        assert_eq!(
            aplicar_border_collapse(
                "<head><STYLE>table{Border-Collapse: collapse !important}\
                 .é{border-width:0 thin}</STYLE></head><td style='border-left: 2PT solid'>border: 1px"
            ),
            format!(
                "<head>{ESTILO_COLAPSO_INICIAL}<STYLE>\
                 table{{Border-Collapse: collapse !important; --colapso: 1 !important}}\
                 .é{{border-width:0 thin; --borda-top: 0px; --borda-right: 1px; \
                 --borda-bottom: 0px; --borda-left: 1px}}</STYLE>{ESTILO_COLAPSO}</head>\
                 <td style='border-left: 2PT solid; \
                 --borda-left: max(1px, round(down, 2pt, 1px))'>border: 1px"
            )
        );
    }

    #[test]
    fn largura_da_borda_no_atalho() {
        for (valor, largura) in [
            ("1px solid rgb(1, 2, 3)", "max(1px, round(down, 1px, 1px))"),
            ("solid .5pt red", "max(1px, round(down, .5pt, 1px))"),
            ("solid", "3px"),
            ("thick double", "5px"),
            ("1px solid var(--cor)", "max(1px, round(down, 1px, 1px))"),
            ("var(--largura) solid", "0px"),
            ("1px none", "0px"),
            ("1px", "0px"),
            ("0 solid", "0px"),
            ("none", "0px"),
            ("", "0px"),
        ] {
            assert_eq!(largura_do_atalho(valor), largura, "{valor}");
        }
    }

    #[test]
    fn mantem_html_sem_border_collapse_ou_malformado() {
        for html in [
            "",
            "<p>border-collapse: collapse</p>",
            "<style>td{border:1px solid}</style>",
            "<style>table{border-collapse:separate}</style>",
            "<style>table{border-collapse: collapse",
        ] {
            assert_eq!(aplicar_border_collapse(html), html);
        }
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
