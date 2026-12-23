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

    /// Arquivo de saída; sem ele, grava na saída padrão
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
    if args.output.is_none() && !args.html && io::stdout().is_terminal() {
        return Err("o PDF não pode ir para o terminal; use -o <ARQUIVO> ou redirecione".into());
    }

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

    match &args.output {
        Some(saida) => fs::write(saida, bytes).map_err(|e| format!("{}: {e}", saida.display()))?,
        None => {
            let mut saida = io::stdout().lock();
            saida.write_all(&bytes)?;
            saida.flush()?;
        }
    }
    Ok(())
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
