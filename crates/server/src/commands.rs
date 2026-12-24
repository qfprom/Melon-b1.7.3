//! Console commands. Operators use the same ones in chat.

use crate::server::Server;
use melon_core::entity::player::throw_item;
use melon_core::log_info;
use melon_core::net::chat::SECTION;
use melon_core::item::{def, ItemStack};
use std::io;

const HELP: [&str; 21] = [
    "Console commands:",
    "   help  or  ?               shows this message",
    "   kick <player>             removes a player from the server",
    "   ban <player>              bans a player from the server",
    "   pardon <player>           pardons a banned player so that they can connect again",
    "   ban-ip <ip>               bans an IP address from the server",
    "   pardon-ip <ip>            pardons a banned IP address so that they can connect again",
    "   op <player>               turns a player into an op",
    "   deop <player>             removes op status from a player",
    "   tp <player1> <player2>    moves one player to the same location as another player",
    "   give <player> <id> [num]  gives a player a resource",
    "   tell <player> <message>   sends a private message to a player",
    "   stop                      gracefully stops the server",
    "   save-all                  forces a server-wide level save",
    "   save-off                  disables terrain saving (useful for backup scripts)",
    "   save-on                   re-enables terrain saving",
    "   list                      lists all currently connected players",
    "   say <message>             broadcasts a message to all players",
    "   time <add|set> <amount>   adds to or sets the world time (0-24000)",
    "   whitelist <on|off|list|add|remove|reload> [player]",
    "                             controls the white list",
];

impl Server {
    /// Run one command line. `by` is the player who typed it, or `None` for the console.
    pub(crate) fn command(&mut self, by: Option<usize>, line: &str) {
        let line = line.trim().trim_start_matches('/');
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some((name, args)) = words.split_first() else { return };
        // Text after the first word, and after the second one.
        let rest = line[name.len()..].trim();
        let after = |word: &str| rest.strip_prefix(word).unwrap_or_default().trim();
        match (name.to_lowercase().as_str(), args) {
            ("help" | "?", _) => HELP.iter().for_each(|l| self.reply(by, l)),
            ("list", _) => {
                let names: Vec<_> = self.players.iter().map(|p| p.name.as_str()).collect();
                self.reply(by, &format!("Connected players: {}", names.join(", ")));
            }
            ("stop", _) => {
                self.announce(by, "Stopping the server..");
                self.stopping = true;
            }
            ("save-all", _) => {
                self.announce(by, "Forcing save..");
                self.save_all();
                self.announce(by, "Save complete.");
            }
            ("save-off", _) => {
                self.announce(by, "Disabling level saving..");
                self.saving = false;
                self.worlds.set_saving(false);
            }
            ("save-on", _) => {
                self.announce(by, "Enabling level saving..");
                self.saving = true;
                self.worlds.set_saving(true);
            }
            ("op", [target]) => {
                let result = self.ops.add(target);
                self.note(by, &format!("Opping {target}"), result);
                self.whisper(target, "eYou are now op!");
            }
            ("deop", [target]) => {
                let result = self.ops.remove(target);
                self.note(by, &format!("De-opping {target}"), result);
                self.whisper(target, "eYou are no longer op!");
            }
            ("ban", [target]) => {
                let result = self.banned.add(target);
                self.note(by, &format!("Banning {target}"), result);
                if let Some(t) = self.find_player(target) {
                    self.kick(t, "Banned by admin");
                }
            }
            ("pardon", [target]) => {
                let result = self.banned.remove(target);
                self.note(by, &format!("Pardoning {target}"), result);
            }
            ("ban-ip", [ip]) => {
                let result = self.banned_ips.add(ip);
                self.note(by, &format!("Banning ip {ip}"), result);
            }
            ("pardon-ip", [ip]) => {
                let result = self.banned_ips.remove(ip);
                self.note(by, &format!("Pardoning ip {ip}"), result);
            }
            ("kick", [target]) => match self.find_player(target) {
                Some(t) => {
                    self.announce(by, &format!("Kicking {}", self.players[t].name));
                    self.kick(t, "Kicked by admin");
                }
                None => self.reply(by, &format!("Can't find user {target}. No kick.")),
            },
            ("tp", [who, to]) => match (self.find_player(who), self.find_player(to)) {
                (None, _) => self.reply(by, &format!("Can't find user {who}. No tp.")),
                (_, None) => self.reply(by, &format!("Can't find user {to}. No tp.")),
                (Some(w), Some(t)) if self.players[w].world != self.players[t].world => {
                    self.reply(by, &format!("User {who} and {to} are in different dimensions. No tp."));
                }
                (Some(w), Some(t)) => {
                    let Some((pos, yaw, pitch)) = self.entity(t).map(|e| ([e.x, e.y, e.z], e.yaw, e.pitch)) else { return };
                    self.teleport(w, pos, yaw, pitch);
                    self.announce(by, &format!("Teleporting {who} to {to}."));
                }
            },
            ("give", [target, id, count @ ..]) if count.len() < 2 => self.give(by, target, id, count.first()),
            ("time", [how @ ("add" | "set"), amount]) => match amount.parse::<i64>() {
                Ok(amount) => {
                    self.worlds.set_time(|time| if *how == "add" { time.wrapping_add(amount) } else { amount });
                    let what = if *how == "add" { "Added" } else { "Set time to" };
                    self.announce(by, &format!("{what} {amount}{}", if *how == "add" { " to time" } else { "" }));
                }
                Err(_) => self.reply(by, &format!("Unable to convert time value, {amount}")),
            },
            ("time", _) => self.reply(by, "Unknown method, use either \"add\" or \"set\""),
            ("say", [_, ..]) => {
                log_info!("server", "[{}] {rest}", self.name_of(by));
                self.broadcast(&format!("{SECTION}d[Server] {rest}"));
            }
            ("tell", [target, _, ..]) => {
                let text = after(target);
                let sender = self.name_of(by);
                log_info!("server", "[{sender}->{target}] {text}");
                if !self.whisper(target, &format!("7{sender} whispers {text}")) {
                    self.reply(by, "There's no player by that name online.");
                }
            }
            ("whitelist", [action, name @ ..]) => self.white_list_command(by, action, name.first().copied()),
            _ => log_info!("server", "Unknown console command. Type \"help\" for help."),
        }
    }

    fn name_of(&self, by: Option<usize>) -> String {
        by.map_or("CONSOLE".into(), |i| self.players[i].name.clone())
    }

    fn reply(&mut self, by: Option<usize>, text: &str) {
        match by {
            Some(i) => self.players[i].tell(text),
            None => log_info!("server", "{text}"),
        }
    }

    /// Tell every operator and the log what happened.
    fn announce(&mut self, by: Option<usize>, text: &str) {
        let name = self.name_of(by);
        let line = format!("{SECTION}7({name}: {text})");
        for player in self.players.iter_mut().filter(|p| self.ops.contains(&p.name)) {
            player.tell(&line);
        }
        log_info!("server", "{name}: {text}");
    }

    /// Announce a change of a list, or why it did not reach the disk.
    fn note(&mut self, by: Option<usize>, text: &str, result: io::Result<()>) {
        self.announce(by, text);
        if let Err(e) = result {
            self.reply(by, &format!("Failed to save the list: {e}"));
        }
    }

    /// Colored message to one player. The text starts with the color code. False when nobody has that name.
    fn whisper(&mut self, target: &str, text: &str) -> bool {
        let found = self.find_player(target);
        if let Some(t) = found {
            self.players[t].tell(&format!("{SECTION}{text}"));
        }
        found.is_some()
    }

    fn give(&mut self, by: Option<usize>, target: &str, id: &str, count: Option<&&str>) {
        let Some(t) = self.find_player(target) else {
            self.reply(by, &format!("Can't find user {target}"));
            return;
        };
        match id.parse::<i32>() {
            Ok(id) if i16::try_from(id).is_ok_and(|id| id > 0 && def(id).is_some()) => {
                let name = self.players[t].name.clone();
                self.announce(by, &format!("Giving {name} some {id}"));
                let count = count.and_then(|c| c.parse::<i64>().ok()).unwrap_or(1).clamp(1, 64) as i8;
                self.act(t, |e, world| throw_item(e, world, ItemStack::new(id as i16, count, 0), false));
            }
            Ok(id) => self.reply(by, &format!("There's no item with id {id}")),
            Err(_) => self.reply(by, &format!("There's no item with id {id}")),
        }
    }

    fn white_list_command(&mut self, by: Option<usize>, action: &str, name: Option<&str>) {
        match (action.to_lowercase().as_str(), name) {
            (state @ ("on" | "off"), _) => {
                self.properties.set("white-list", if state == "on" { "true" } else { "false" });
                let result = self.properties.save();
                self.note(by, &format!("Turned {state} white-listing"), result);
            }
            ("list", _) => {
                let names: Vec<_> = self.white_list.iter().collect();
                let line = format!("White-listed players: {}", names.join(" "));
                self.reply(by, &line);
            }
            ("add", Some(name)) => {
                let result = self.white_list.add(name);
                self.note(by, &format!("Added {name} to white-list"), result);
            }
            ("remove", Some(name)) => {
                let result = self.white_list.remove(name);
                self.note(by, &format!("Removed {name} from white-list"), result);
            }
            ("reload", _) => {
                let result = self.white_list.reload();
                self.note(by, "Reloaded white-list from file", result);
            }
            _ => self.reply(by, "Use whitelist on, off, list, add, remove or reload"),
        }
    }
}
