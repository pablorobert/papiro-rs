//! Template HTML com `${placeholders}` + JSON → PDF.
//!
//! [`preencher`] produz o HTML e [`gerar_pdf`] o converte.

mod template;

use std::path::Path;

use fulgur::{Backend, Engine, EngineExt};

pub use template::{Erro, Motivo, preencher};

/// Converte HTML em PDF.
///
/// CSS externo e imagens são lidos de `pasta_base` e suas subpastas; nada fora dela é lido, nem
/// da rede.
///
/// Um elemento `position: running()` herda o alinhamento de onde está no documento, não o da caixa
/// de margem: para centralizar o cabeçalho, declare `text-align: center` nele.
///
/// Defeitos do fulgur 0.45 a contornar no CSS do template:
/// - `border-collapse` desenha as linhas internas com o dobro da largura.
/// - `<thead>` e `<tfoot>` repetidos em várias páginas só têm a borda superior na primeira e a
///   inferior na última; `exemplos/nave/estilo.css` mostra como repor a superior com um gradiente.
/// - Fundo de `<tr>` cobre a célula com `rowspan` vinda de linha anterior; ponha o fundo nas
///   células, não na linha.
pub fn gerar_pdf(html: &str, pasta_base: &Path) -> fulgur::Result<Vec<u8>> {
    Engine::builder()
        .base_path(pasta_base)
        .build()
        .render_html_with(Backend::Raikiri, html)
}

/// Fixam o que o motor Blitz errava, para uma atualização do fulgur não trazer de volta.
#[cfg(test)]
mod tests {
    use super::*;

    fn pdf(css: &str, corpo: &str) -> Vec<u8> {
        let html = format!("<html><head><style>{css}</style></head><body>{corpo}</body></html>");
        gerar_pdf(&html, Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    /// Sem `element()` que o use, um elemento `running()` não aparece em lugar nenhum.
    #[test]
    fn running_em_style_nao_sai_no_corpo() {
        let corpo = "<div class=\"topo\">Topo</div><p>Corpo</p>";
        let escondido = pdf(".topo { display: none }", corpo);

        assert_eq!(pdf(".topo { position: running(topo) }", corpo), escondido);
        assert_ne!(pdf("", corpo), escondido);
    }

    #[test]
    fn css_de_tabela_e_recuo_tem_efeito() {
        let tabela = "<table><tr><td>a</td><td>b</td></tr></table>";
        let borda = "td { border: 1px solid black }";
        assert_ne!(
            pdf(
                &format!("{borda} table {{ border-collapse: collapse }}"),
                tabela
            ),
            pdf(borda, tabela)
        );
        assert_ne!(
            pdf(
                "table { border-collapse: collapse } tr { border: 1px solid red }",
                tabela
            ),
            pdf("table { border-collapse: collapse }", tabela)
        );
        assert_ne!(
            pdf(
                "",
                "<table><tr><td rowspan=\"2\">a</td><td>b</td></tr><tr><td>c</td></tr></table>"
            ),
            pdf(
                "",
                "<table><tr><td>a</td><td>b</td></tr><tr><td>c</td></tr></table>"
            )
        );
        assert_ne!(
            pdf("p { text-indent: 3em }", "<p>Dragão</p>"),
            pdf("", "<p>Dragão</p>")
        );
    }

    #[test]
    fn nao_le_css_fora_da_pasta_base() {
        let raiz = std::env::temp_dir().join(format!("rustpdf-{}", std::process::id()));
        let base = raiz.join("base");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(raiz.join("fora.css"), "p { color: red }").unwrap();
        std::fs::write(base.join("dentro.css"), "p { color: red }").unwrap();
        let com_css = |href: &str| {
            let html = format!(
                "<html><head><link rel=\"stylesheet\" href=\"{href}\"></head>\
                 <body><p>Dragão</p></body></html>"
            );
            gerar_pdf(&html, &base).unwrap()
        };

        let sem_efeito = com_css("inexistente.css");
        let dentro = com_css("dentro.css");
        let fora = com_css("../fora.css");
        std::fs::remove_dir_all(&raiz).unwrap();

        assert_ne!(dentro, sem_efeito);
        assert_eq!(fora, sem_efeito);
    }
}
