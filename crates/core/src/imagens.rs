//! Confere as imagens antes de gerar o PDF, porque o fulgur ignora as que não consegue carregar.
//!
//! Usa o parser e o carregador do próprio motor, para aceitar exatamente o que ele aceita.

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
};

use raikiri_html::{ParseOptions, UncascadedDocument, effective_document_base_url};
use raikiri_net::ImageResolver;
use raikiri_traits::{
    FetchOutcome, FetchedResource, NetworkError, NetworkProvider, ReplacedResolver, Request,
    ResolverError, ResolverRequest,
};
use url::Url;

/// Imagem que não pode ser usada. Não carrega o `src`, que pode vir do JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ErroImagem {
    /// Posição do `<img>` no documento, a partir de 1.
    pub posicao: usize,
    pub motivo: MotivoImagem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MotivoImagem {
    /// `src` ausente ou vazio.
    SemSrc,
    /// O arquivo não existe, está fora da pasta base ou é um endereço de rede.
    NaoEncontrada,
    /// O conteúdo está corrompido ou em formato não suportado.
    Invalida,
}

impl fmt::Display for ErroImagem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "imagem {} do documento: ", self.posicao)?;
        match self.motivo {
            MotivoImagem::SemSrc => write!(f, "sem `src`"),
            MotivoImagem::NaoEncontrada => write!(f, "não encontrada na pasta do template"),
            MotivoImagem::Invalida => write!(f, "corrompida ou em formato não suportado"),
        }
    }
}

impl std::error::Error for ErroImagem {}

/// Confere todo `<img>` do documento. Imagens de CSS não são conferidas.
pub(crate) fn conferir(html: &str, pasta_base: &Path) -> Result<(), crate::ErroPdf> {
    let raiz = pasta_base.canonicalize().map_err(crate::erro_motor)?;
    let documento = raikiri_html::parse(html.as_bytes(), &ParseOptions::new())
        .map_err(|e| crate::erro_motor(fulgur::Error::HtmlParse(e.to_string())))?;
    let base = url_base(&documento, &raiz);
    let imagens = ImageResolver::new(PastaBase(raiz));

    (0..documento.dom.node_count())
        .filter_map(|id| documento.dom.get_node(id))
        .filter(|no| no.is_in_document() && no.tag_name() == Some("img"))
        .enumerate()
        .try_for_each(|(i, no)| {
            carregar(no.attribute("src"), base.as_ref(), &imagens).map_err(|motivo| ErroImagem {
                posicao: i + 1,
                motivo,
            })
        })?;
    Ok(())
}

fn url_base(documento: &UncascadedDocument, raiz: &Path) -> Option<Url> {
    let pasta = Url::from_directory_path(raiz).ok();
    effective_document_base_url(documento, pasta.as_ref())
}

fn carregar(
    src: Option<&str>,
    base: Option<&Url>,
    imagens: &ImageResolver<PastaBase>,
) -> Result<(), MotivoImagem> {
    let src = src
        .filter(|s| !s.trim().is_empty())
        .ok_or(MotivoImagem::SemSrc)?;
    let url = Url::parse(src)
        .ok()
        .or_else(|| base?.join(src).ok())
        .ok_or(MotivoImagem::NaoEncontrada)?;
    match imagens.resolve(ResolverRequest::new(&url)) {
        Ok(_) => Ok(()),
        Err(ResolverError::Network(_)) => Err(MotivoImagem::NaoEncontrada),
        Err(_) => Err(MotivoImagem::Invalida),
    }
}

/// Lê apenas arquivos dentro da pasta, com as mesmas regras do fulgur.
struct PastaBase(PathBuf);

impl NetworkProvider for PastaBase {
    fn fetch_one_hop(&self, pedido: Request) -> Result<FetchOutcome, NetworkError> {
        let recusado = || NetworkError::Io(io::ErrorKind::NotFound.into());
        let local = pedido.url.scheme() == "file"
            && matches!(pedido.url.host_str(), None | Some("" | "localhost"));
        let caminho = pedido
            .url
            .to_file_path()
            .ok()
            .filter(|_| local)
            .ok_or_else(recusado)?
            .canonicalize()
            .map_err(NetworkError::Io)?;
        if !caminho.starts_with(&self.0) {
            return Err(recusado());
        }
        let svg = caminho
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("svg"));
        let bytes = fs::read(&caminho).map_err(NetworkError::Io)?;
        Ok(FetchOutcome::Body(
            FetchedResource::new(bytes.into(), pedido.url)
                .content_type(svg.then(|| "image/svg+xml".to_owned())),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErroPdf;

    const GIF: &str =
        "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
    const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\">\
                       <rect width=\"9\" height=\"9\"/></svg>";

    fn erro(corpo: &str, base: &Path) -> Option<(usize, MotivoImagem)> {
        match conferir(&format!("<html><body>{corpo}</body></html>"), base) {
            Ok(()) => None,
            Err(ErroPdf::Imagem(e)) => Some((e.posicao, e.motivo)),
            Err(e) => panic!("{e}"),
        }
    }

    #[test]
    fn aponta_a_imagem_com_problema() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR"));
        let boa = format!("<img src=\"{GIF}\">");

        assert_eq!(erro(&boa, base), None);
        assert_eq!(erro("<!-- <img src=\"x.png\"> -->", base), None);
        for (src, motivo) in [
            ("", MotivoImagem::SemSrc),
            ("nada.png", MotivoImagem::NaoEncontrada),
            ("https://exemplo.invalid/a.png", MotivoImagem::NaoEncontrada),
            ("Cargo.toml", MotivoImagem::Invalida),
            ("data:image/png;base64,AAAA", MotivoImagem::Invalida),
        ] {
            let corpo = format!("{boa}<img src=\"{src}\">");
            assert_eq!(erro(&corpo, base), Some((2, motivo)), "{src}");
        }
        assert_eq!(erro("<img>", base), Some((1, MotivoImagem::SemSrc)));
    }

    #[test]
    fn so_le_imagem_da_pasta_base() {
        let raiz = std::env::temp_dir().join(format!("papiro-img-{}", std::process::id()));
        let base = raiz.join("base");
        fs::create_dir_all(base.join("sub pasta")).unwrap();
        fs::write(raiz.join("fora.svg"), SVG).unwrap();
        fs::write(base.join("sub pasta/dentro.svg"), SVG).unwrap();

        let dentro = erro("<img src=\"sub pasta/dentro.svg\">", &base);
        let fora = erro("<img src=\"../fora.svg\">", &base);
        fs::remove_dir_all(&raiz).unwrap();

        assert_eq!(dentro, None);
        assert_eq!(fora, Some((1, MotivoImagem::NaoEncontrada)));
    }
}
