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
