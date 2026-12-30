mod crypto;
mod password;
mod seed;
mod stego;
mod vault;

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use zeroize::Zeroizing;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {

    Password,
    Create {
        #[arg(required = true, num_args = 3..)]
        images: Vec<PathBuf>,
        /// Pasta de saída
        #[arg(short, long)]
        out: PathBuf,
        /// Número de passwords (signatários)
        #[arg(short, long, default_value_t = 3)]
        signatarios: usize,
        /// Quantas são precisas para abrir
        #[arg(short, long, default_value_t = 2)]
        quorum: usize,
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

fn ask_quorum() -> Result<Vec<Zeroizing<String>>> {
    let mut list = Vec::new();
    while list.len() < vault::MAX_PASSWORDS {
        let p = hidden(&format!("Password {} (Enter para terminar): ", list.len() + 1))?;
        if p.is_empty() {
            break;
        }
        list.push(p);
    }
    Ok(list)
}

fn run() -> Result<()> {
    match Cli::parse().cmd {
        Cmd::Password => println!("{}", password::generate()?.as_str()),
        Cmd::Create { images, out, signatarios, quorum } => {
            if !(2..=vault::MAX_PASSWORDS).contains(&signatarios) || !(2..=signatarios).contains(&quorum) {
                return Err("usa 2 a 8 signatários e um quórum entre 2 e esse número".into());
            }
            let words = hidden("Seed BIP39 (12 ou 24 palavras, oculta): ")?;
            seed::encode(&words, "")?; // falha cedo
            let passphrase = confirmed("Passphrase BIP39 (Enter se não houver)")?;
            let passwords = (1..=signatarios)
                .map(|i| confirmed(&format!("Password do signatário {i}")))
                .collect::<Result<Vec<_>>>()?;
            println!("A derivar a chave...");
            let files = vault::create(&words, &passphrase, &images, &passwords, quorum, &out)?;
            println!("Cofre criado e verificado:");
            files.iter().for_each(|f| println!("  {}", f.display()));
        }
        Cmd::Verify { images } => {
            vault::recover(&images, &ask_quorum()?)?;
            println!("Cofre válido.");
        }
        Cmd::Recover { images } => {
            let s = vault::recover(&images, &ask_quorum()?)?;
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
        }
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