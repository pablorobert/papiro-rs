use std::{
    error::Error,
    fs,
    io::{self, IsTerminal, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::Parser;

/// Gera PDF a partir de um template HTML com ${placeholders} e um JSON com os dados.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// Template HTML; CSS e imagens são lidos da pasta dele
    template: PathBuf,

    /// JSON com os dados; "-" lê da entrada padrão
    dados: PathBuf,

    /// Arquivo de saída; sem ele, output.pdf no terminal ou a saída padrão se redirecionada
    #[arg(short, long, value_name = "ARQUIVO")]
    output: Option<PathBuf>,

    /// Grava o template preenchido, sem gerar o PDF
    #[arg(long)]
    html: bool,
}

fn main() -> ExitCode {
    match executar(&Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erro: {e}");
            ExitCode::FAILURE
        }
    }
}

fn executar(args: &Args) -> Result<(), Box<dyn Error>> {
    let template = args.template.display();
    let fonte = ler(&args.template)?;
    let json = ler_dados(&args.dados)?;
    let html = papiro_core::preencher(&fonte, &json).map_err(|e| format!("{template}: {e}"))?;

    let bytes = if args.html {
        html.into_bytes()
    } else {
        let caminho = fs::canonicalize(&args.template)?;
        papiro_core::gerar_pdf(&html, caminho.parent().unwrap_or(Path::new(".")))?
    };

    match destino(args, io::stdout().is_terminal()) {
        Some(saida) => {
            fs::write(saida, bytes).map_err(|e| format!("{}: {e}", saida.display()))?;
            if args.output.is_none() {
                eprintln!("gravado em {}", saida.display());
            }
        }
        None => {
            let mut saida = io::stdout().lock();
            saida.write_all(&bytes)?;
            saida.flush()?;
        }
    }
    Ok(())
}

/// Arquivo de saída, ou `None` para a saída padrão. O PDF é binário e não vai para o terminal.
fn destino(args: &Args, terminal: bool) -> Option<&Path> {
    match &args.output {
        Some(arquivo) => Some(arquivo),
        None if terminal && !args.html => Some(Path::new("output.pdf")),
        None => None,
    }
}

fn ler_dados(caminho: &Path) -> Result<serde_json::Value, String> {
    let (nome, texto) = if caminho == Path::new("-") {
        let mut texto = String::new();
        io::stdin()
            .read_to_string(&mut texto)
            .map_err(|e| format!("entrada padrão: {e}"))?;
        ("entrada padrão".to_string(), texto)
    } else {
        (caminho.display().to_string(), ler(caminho)?)
    };
    serde_json::from_str(&texto).map_err(|e| format!("{nome}: {e}"))
}

fn ler(caminho: &Path) -> Result<String, String> {
    fs::read_to_string(caminho).map_err(|e| format!("{}: {e}", caminho.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_o_pdf_no_terminal_usa_o_arquivo_padrao() {
        let destino = |extras: &[&str], terminal| {
            let args = ["papiro", "t.html", "d.json"].iter().chain(extras);
            destino(&Args::parse_from(args), terminal).map(Path::to_path_buf)
        };

        assert_eq!(destino(&[], true), Some("output.pdf".into()));
        assert_eq!(destino(&[], false), None);
        assert_eq!(destino(&["--html"], true), None);
        assert_eq!(destino(&["-o", "x.pdf"], true), Some("x.pdf".into()));
    }
}
