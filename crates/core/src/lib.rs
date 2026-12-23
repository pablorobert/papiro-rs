//! Template HTML com `${placeholders}` + JSON → PDF.
//!
//! [`preencher`] produz o HTML e [`gerar_pdf`] o converte.

mod ajustes;
mod template;

use std::path::Path;

use fulgur::{Engine, asset::AssetBundle};

pub use template::{Erro, Motivo, preencher};

const IMAGENS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "svg"];

/// Converte HTML em PDF.
///
/// CSS externo e imagens vêm só de `pasta_base`. Imagens precisam estar direto nela, não em
/// subpastas, e são referenciadas pelo nome do arquivo.
///
/// Limites do fulgur 0.45: SVG em `<img>` é ignorado; embutir o `<svg>` no HTML. `text-indent`,
/// `border-collapse` e o alinhamento padrão de cabeçalho e rodapé não funcionam em CSS externo com
/// `media` ou `@import`, nem em CSS de subpasta com `url()`.
pub fn gerar_pdf(html: &str, pasta_base: &Path) -> fulgur::Result<Vec<u8>> {
    let html = ajustes::aplicar(html, pasta_base);
    Engine::builder()
        .base_path(pasta_base)
        .assets(imagens(pasta_base)?)
        .build()
        .render(&html)
}

/// O fulgur não busca `<img src>` no disco: cada imagem precisa ser registrada antes.
fn imagens(pasta: &Path) -> fulgur::Result<AssetBundle> {
    let mut assets = AssetBundle::new();
    for entrada in std::fs::read_dir(pasta)? {
        let caminho = entrada?.path();
        let eh_imagem = caminho
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| IMAGENS.iter().any(|i| e.eq_ignore_ascii_case(i)));
        if let (true, Some(nome)) = (eh_imagem, caminho.file_name().and_then(|n| n.to_str())) {
            assets.add_image_file(nome, &caminho)?;
        }
    }
    Ok(assets)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sem `element()` que o use, um elemento `running()` não aparece em lugar nenhum.
    #[test]
    fn running_em_style_nao_sai_no_corpo() {
        let pdf = |css: &str| {
            let html = format!(
                "<html><head><style>.topo {{ {css} }}</style></head>\
                 <body><div class=\"topo\">Topo</div><p>Corpo</p></body></html>"
            );
            gerar_pdf(&html, Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap()
        };
        let escondido = pdf("display: none");

        assert_eq!(pdf("position: running(topo)"), escondido);
        assert_ne!(pdf("color: black"), escondido);
    }

    #[test]
    fn border_collapse_sobrepoe_bordas_so_na_tabela_que_pede() {
        let pdf = |css: &str| {
            let html = format!(
                "<html><head><style>* {{ margin: 0 }} td {{ border: 0.5pt solid black }} {css}\
                 </style></head><body><table class=\"a\"><tr><td>a</td><td>b</td></tr>\
                 <tr><td>c</td><td>d</td></tr></table></body></html>"
            );
            gerar_pdf(&html, Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap()
        };
        let separada = pdf("");

        assert_ne!(pdf("table { border-collapse: collapse }"), separada);
        assert_eq!(pdf(".outra { border-collapse: collapse }"), separada);
        assert_eq!(
            pdf("table { border-collapse: collapse } .a { border-collapse: separate }"),
            separada
        );
    }

    #[test]
    fn text_indent_recua_sem_estragar_before_nem_flex() {
        let pdf = |css: &str, corpo: &str| {
            let html = format!(
                "<html><head><style>{css} .s::before {{ content: \"§ \" }} \
                 .f {{ display: flex; justify-content: space-between }}</style></head>\
                 <body>{corpo}</body></html>"
            );
            gerar_pdf(&html, Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap()
        };
        let recuo = "body { text-indent: 3em }";

        let paragrafo = "<div><p>Dragão</p></div>";
        assert_ne!(pdf(recuo, paragrafo), pdf("", paragrafo));
        for intacto in [
            "<p class=\"s\">Dragão</p>",
            "<div class=\"f\"><span>a</span><span>b</span></div>",
        ] {
            assert_eq!(pdf(recuo, intacto), pdf("", intacto), "{intacto}");
        }
    }
}
