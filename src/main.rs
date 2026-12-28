mod crypto;
mod seed;
mod stego;
mod vault;

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use zeroize::Zeroizing;

pub type Result<T> = std::result::Result<T, String>;

/// Guarda uma seed BIP39 em N imagens; são precisas todas para a recuperar.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Cria um cofre a partir de 3 a 32 imagens
    #[arg(short = 'c', long = "create", num_args = 3..=32, value_name = "IMAGEM")]
    create: Option<Vec<PathBuf>>,
    /// Verifica um cofre sem mostrar a seed
    #[arg(short = 'v', long = "verify", num_args = 3..=32, value_name = "IMAGEM")]
    verify: Option<Vec<PathBuf>>,
    /// Recupera e mostra a seed
    #[arg(short = 'r', long = "recover", num_args = 3..=32, value_name = "IMAGEM")]
    recover: Option<Vec<PathBuf>>,
    /// Pasta de saída usada com --create
    #[arg(short = 'o', long = "out", value_name = "PASTA")]
    out: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Cria um cofre em cópias das imagens indicadas
    Create {
        #[arg(required = true, num_args = 3..)]
        images: Vec<PathBuf>,
        /// Pasta de saída
        #[arg(short, long)]
        out: PathBuf,
    },
    /// Verifica um cofre sem mostrar a seed
    Verify {
        #[arg(required = true, num_args = 3..)]
        images: Vec<PathBuf>,
    },
    /// Recupera e mostra a seed
    Recover {
        #[arg(required = true, num_args = 3..)]
        images: Vec<PathBuf>,
    },
}

fn hidden(prompt: &str) -> Result<Zeroizing<String>> {
    rpassword::prompt_password(prompt)
        .map(Zeroizing::new)
        .map_err(|e| e.to_string())
}

fn confirmed(what: &str) -> Result<Zeroizing<String>> {
    let a = hidden(&format!("{what}: "))?;
    if a != hidden(&format!("Repete {what}: "))? {
        return Err("os valores não coincidem".into());
    }
    Ok(a)
}

fn ask_passwords(images: &[PathBuf], confirm: bool) -> Result<Vec<Zeroizing<String>>> {
    images
        .iter()
        .map(|p| {
            let label = format!("Password de {}", p.display());
            if confirm {
                confirmed(&label)
            } else {
                hidden(&format!("{label}: "))
            }
        })
        .collect()
}

fn read_answer(prompt: &str) -> Result<String> {
    print!("{prompt}");
    io::stdout().flush().map_err(|e| e.to_string())?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer).map_err(|e| e.to_string())?;
    Ok(answer.trim().to_string())
}

fn ask_seed() -> Result<Zeroizing<String>> {
    loop {
        let choice = read_answer("Escolhe o tamanho da seed:\n  1 - 12 palavras\n  2 - 24 palavras\nOpção: ")?;
        let word_count = match choice.as_str() {
            "1" | "12" => 12,
            "2" | "24" => 24,
            _ => {
                println!("Opção inválida. Escolhe 1 ou 2.");
                continue;
            }
        };

        loop {
            let entered = read_answer(&format!("Escreve a seed de {word_count} palavras: "))?;
            let clean = entered.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
            let actual = clean.split_whitespace().count();
            if actual != word_count {
                println!("Esta seed tem {actual} palavras; são necessárias {word_count}. Tenta novamente.");
                continue;
            }

            if let Err(error) = seed::encode(&clean, "") {
                println!("Seed inválida: {error}");
                continue;
            }

            println!("Seed digitada: {clean}");
            let confirmation = read_answer("A seed está correta? Escreve SIM para continuar ou NÃO para repetir: ")?;
            if confirmation.eq_ignore_ascii_case("sim") {
                return Ok(Zeroizing::new(clean));
            }
            if confirmation.eq_ignore_ascii_case("não") || confirmation.eq_ignore_ascii_case("nao") {
                break;
            }
            println!("Resposta inválida. Escreve SIM ou NÃO.");
        }
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();

    if let Some(cmd) = cli.cmd {
        if cli.create.is_some() || cli.verify.is_some() || cli.recover.is_some() || cli.out.is_some() {
            return Err("não misture subcomandos com -c, -v, -r ou -o".into());
        }
        return run_subcommand(cmd);
    }

    let modes = usize::from(cli.create.is_some())
        + usize::from(cli.verify.is_some())
        + usize::from(cli.recover.is_some());
    if modes == 0 {
        return Err("escolha uma ação: create/verify/recover, -c/-v/-r ou --help".into());
    }
    if modes != 1 {
        return Err("use apenas uma ação: -c, -v ou -r".into());
    }

    if let Some(images) = cli.create {
        let out = cli.out.ok_or("--create exige -o/--out PASTA")?;
        return create_vault(images, out);
    }
    if let Some(images) = cli.verify {
        if cli.out.is_some() {
            return Err("-o/--out só pode ser usado com -c/--create".into());
        }
        return verify_vault(images);
    }
    if let Some(images) = cli.recover {
        if cli.out.is_some() {
            return Err("-o/--out só pode ser usado com -c/--create".into());
        }
        return recover_vault(images);
    }

    Ok(())
}

fn run_subcommand(cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::Create { images, out } => create_vault(images, out),
        Cmd::Verify { images } => verify_vault(images),
        Cmd::Recover { images } => recover_vault(images),
    }
}

fn create_vault(images: Vec<PathBuf>, out: PathBuf) -> Result<()> {
    let words = ask_seed()?;
    let passphrase = confirmed("Passphrase BIP39 (Enter se não houver)")?;
    let passwords = ask_passwords(&images, true)?;
    let files = vault::create(&words, &passphrase, &images, &passwords, &out)?;
    println!("Cofre criado e verificado:");
    files.iter().for_each(|f| println!("  {}", f.display()));
    Ok(())
}

fn verify_vault(images: Vec<PathBuf>) -> Result<()> {
    vault::recover(&images, &ask_passwords(&images, false)?)?;
    println!("Cofre válido.");
    Ok(())
}

fn recover_vault(images: Vec<PathBuf>) -> Result<()> {
    let s = vault::recover(&images, &ask_passwords(&images, false)?)?;
    print!("A seed vai aparecer no ecrã. Escreve MOSTRAR para continuar: ");
    io::stdout().flush().map_err(|e| e.to_string())?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer).map_err(|e| e.to_string())?;
    if answer.trim() != "MOSTRAR" {
        return Err("cancelado".into());
    }
    println!("\nSeed: {}", s.words.as_str());
    if !s.passphrase.is_empty() {
        println!("Passphrase BIP39: {}", s.passphrase.as_str());
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Erro: {e}");
            ExitCode::FAILURE
        }
    }
}
