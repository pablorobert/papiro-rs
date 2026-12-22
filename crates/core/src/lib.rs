//! Template HTML com `${placeholders}` + JSON → PDF.
//!
//! [`preencher`] produz o HTML e [`gerar_pdf`] o converte.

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
/// Limites do fulgur 0.45: SVG em `<img>` é ignorado (embutir o `<svg>` no HTML), e elementos
/// `position: running()` aparecem também no corpo se o CSS estiver em `<style>` (usar `<link>`).
pub fn gerar_pdf(html: &str, pasta_base: &Path) -> fulgur::Result<Vec<u8>> {
    Engine::builder()
        .base_path(pasta_base)
        .assets(imagens(pasta_base)?)
        .build()
        .render(html)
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
