use joplin_lite::{JoplinDatabase, JoplinError, JoplinNotebook, JoplinPasswordProvider};
use std::collections::HashMap;
use std::env;

async fn print<P: JoplinPasswordProvider>(db: &JoplinDatabase<P>) {
    async fn print_internal<P: JoplinPasswordProvider>(
        db: &JoplinDatabase<P>,
        notebook: &JoplinNotebook,
        prefix: &str,
    ) {
        let error;
        let title = match notebook.get_title(db).await {
            Ok(title) => title,
            Err(e) => {
                error = format!("decryption error: {e}");
                &error
            }
        };
        println!("{}{}:", prefix, title);
        let next_prefix = format!("{}  ", prefix);
        for subnotebook in notebook.get_notebooks() {
            Box::pin(print_internal(db, subnotebook, &next_prefix)).await;
        }
        let futures: Vec<_> = notebook
            .get_notes()
            .iter()
            .map(|note| note.get_contents(db))
            .collect();
        for result in futures::future::join_all(futures).await {
            let error;
            let first_line = match result {
                Ok(contents) => contents.lines().next().unwrap_or(""),
                Err(e) => {
                    error = format!("decryption error: {e}");
                    &error
                }
            };
            println!("{}{}", next_prefix, first_line);
        }
    }
    for notebook in db.get_notebooks() {
        print_internal(db, notebook, "  ").await;
    }
}

struct ConsolePasswordProvider {
    known_passwords: HashMap<String, String>,
}

impl ConsolePasswordProvider {
    fn new() -> ConsolePasswordProvider {
        ConsolePasswordProvider {
            known_passwords: HashMap::new(),
        }
    }
}

impl JoplinPasswordProvider for ConsolePasswordProvider {
    fn get_password(&mut self, key_id: &str) -> Result<String, JoplinError> {
        if let Some(password) = self.known_passwords.get(key_id) {
            Ok(String::from(password))
        } else {
            let password =
                rpassword::prompt_password(format!("Enter password for key {}:", key_id))?;
            self.known_passwords
                .insert(String::from(key_id), password.clone());
            Ok(password)
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), JoplinError> {
    println!("Welcome to Joplin lite!");

    let mut args = env::args_os();
    let Some(path) = args.nth(1) else {
        eprintln!("Usage: print_notes <path>");
        std::process::exit(2);
    };

    let db = JoplinDatabase::from_path_with_password(&path, ConsolePasswordProvider::new())?;
    println!("Contents of {}:", path.to_string_lossy());
    print(&db).await;

    Ok(())
}
