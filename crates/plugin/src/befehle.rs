//! Befehle `/minigames` und `/adminminigames`.

use pumpkin_plugin_api::command::{
    Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType,
};
use pumpkin_plugin_api::commands::CommandHandler;
use pumpkin_plugin_api::common::NamedColor;
use pumpkin_plugin_api::{Context, Server};

use crate::anzeige::nachricht;
use crate::zustand::Seite;
use crate::{menue, spiel};

pub const RECHT_ADMIN: &str = "bameminigames:admin";
pub const RECHT_SPIELEN: &str = "bameminigames:spielen";

fn fehler(text: &str) -> CommandError {
    CommandError::CommandFailed(nachricht(text, NamedColor::Red))
}

fn antwort(sender: &CommandSender, text: &str, farbe: NamedColor) {
    sender.send_message(nachricht(text, farbe));
}

/// Liest das Greedy-Argument „args“ als Wörter (klein geschrieben).
fn woerter(args: &ConsumedArgs) -> Vec<String> {
    let text = match args.get_value("args") {
        Arg::Simple(t) | Arg::Msg(t) => t,
        _ => String::new(),
    };
    text.split_whitespace().map(str::to_lowercase).collect()
}

// ---------- /minigames ----------

struct MinigamesHilfe;

impl CommandHandler for MinigamesHilfe {
    async fn handle(&self, sender: CommandSender, _server: Server, _args: ConsumedArgs) -> Result<i32, CommandError> {
        antwort(&sender, "/minigames join – bei Farbrausch mitspielen", NamedColor::Gray);
        antwort(&sender, "/minigames leave – nicht mehr mitspielen", NamedColor::Gray);
        for zeile in spiel::status() {
            antwort(&sender, &zeile, NamedColor::Gray);
        }
        Ok(1)
    }
}

struct MinigamesArgs;

impl CommandHandler for MinigamesArgs {
    async fn handle(&self, sender: CommandSender, server: Server, args: ConsumedArgs) -> Result<i32, CommandError> {
        let w = woerter(&args);
        let Some(spieler) = sender.as_player() else {
            return Err(fehler("Dieser Befehl ist nur für Spieler."));
        };
        match w.first().map(String::as_str) {
            Some("join" | "beitreten") => match spiel::beitreten(&server, &spieler).await {
                Ok(m) => antwort(&sender, &m, NamedColor::Green),
                Err(m) => return Err(fehler(&m)),
            },
            Some("leave" | "verlassen") => {
                let name = spieler.get_name();
                if spiel::verlassen(&server, &name).await {
                    antwort(&sender, "Du spielst nicht mehr mit.", NamedColor::Green);
                } else {
                    antwort(&sender, "Du warst nicht angemeldet.", NamedColor::Gray);
                }
            }
            _ => return Err(fehler("Benutzung: /minigames join oder /minigames leave")),
        }
        Ok(1)
    }
}

// ---------- /adminminigames ----------

struct AdminMenue;

impl CommandHandler for AdminMenue {
    async fn handle(&self, sender: CommandSender, _server: Server, _args: ConsumedArgs) -> Result<i32, CommandError> {
        if !sender.has_permission(RECHT_ADMIN.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }
        let Some(spieler) = sender.as_player() else {
            antwort(&sender, "Das Menü gibt es nur im Spiel. Von der Konsole: /adminminigames start|stop farbrausch", NamedColor::Gray);
            return Ok(1);
        };
        menue::oeffne(&spieler, Seite::Start).await;
        Ok(1)
    }
}

struct AdminArgs;

impl CommandHandler for AdminArgs {
    async fn handle(&self, sender: CommandSender, server: Server, args: ConsumedArgs) -> Result<i32, CommandError> {
        if !sender.has_permission(RECHT_ADMIN.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }
        let w = woerter(&args);
        let aktion = w.first().map(String::as_str);
        let spiel_name = w.get(1).map(String::as_str).unwrap_or("farbrausch");
        if spiel_name != "farbrausch" {
            return Err(fehler(&format!("Unbekanntes Minispiel „{spiel_name}“. Verfügbar: farbrausch")));
        }
        match aktion {
            Some("start") => match spiel::starte(&server).await {
                Ok(m) => antwort(&sender, &m, NamedColor::Green),
                Err(m) => return Err(fehler(&m)),
            },
            Some("stop" | "stopp") => {
                if spiel::stoppe(&server, Some("Farbrausch wurde von einem Admin gestoppt.")).await {
                    antwort(&sender, "Farbrausch gestoppt, Spielfeld zurückgesetzt.", NamedColor::Green);
                } else {
                    return Err(fehler("Farbrausch läuft gerade nicht."));
                }
            }
            Some("menu" | "menue" | "menü") => {
                return AdminMenue.handle(sender, server, args).await;
            }
            _ => return Err(fehler("Benutzung: /adminminigames [start|stop farbrausch]")),
        }
        Ok(1)
    }
}

pub async fn registriere(context: &Context) {
    let greedy = || CommandNode::argument("args", &ArgumentType::String(StringType::Greedy));

    let minigames = Command::new(&["minigames".to_string()], "Minispiele: beitreten oder verlassen")
        .execute(MinigamesHilfe)
        .then(greedy().execute(MinigamesArgs));
    context.register_command(minigames, RECHT_SPIELEN.to_string()).await;

    let admin = Command::new(&["adminminigames".to_string()], "Minispiele verwalten")
        .execute(AdminMenue)
        .then(greedy().execute(AdminArgs));
    context.register_command(admin, RECHT_ADMIN.to_string()).await;
}
