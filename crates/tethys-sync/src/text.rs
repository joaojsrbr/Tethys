//! Normaliza o texto rico das fontes (tags HTML/Unity do jogo) para um formato simples:
//! quebras de linha reais e destaques entre `**`.

use crate::overlay::Cmd;

/// Converte o markup da fonte em texto com destaques `**…**`.
pub fn rich(input: &str) -> String {
    let s = gender_variants(input);
    let mut out = String::with_capacity(s.len());
    // Pilha: cada <span>/<color> aberto diz se abriu um destaque.
    let mut stack: Vec<bool> = Vec::new();
    let mut rest = s.as_str();
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('>') else {
            out.push_str(&rest[i..]);
            rest = "";
            break;
        };
        let tag = &rest[i + 1..i + j];
        rest = &rest[i + j + 1..];
        let lower = tag.to_ascii_lowercase();
        let name = lower.trim_start_matches('/').split(|c: char| c.is_whitespace() || c == '=').next().unwrap_or("");
        let closing = lower.starts_with('/');
        match (name, closing) {
            ("br", _) => out.push('\n'),
            ("te", false) => out.push_str("**"),
            ("te", true) => out.push_str("**"),
            ("span" | "color", false) => {
                let emph = lower.contains("color") || lower.contains("font-bold");
                if emph {
                    out.push_str("**");
                }
                stack.push(emph);
            }
            ("span" | "color", true)
                if stack.pop().unwrap_or(false) => {
                    out.push_str("**");
                }
            _ => {} // <size>, <b>, <i>, desconhecidas: some
        }
    }
    out.push_str(rest);
    tidy(&out.replace("{PlayerName}", "Rover").replace("&nbsp;", " ").replace("\\n", "\n").replace("\r", ""))
}

/// `{Male=o;Female=a}` → `o/a`.
fn gender_variants(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("{Male=") {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('}') else { break };
        let inner = &rest[i + 1..i + j];
        let mut male = "";
        let mut female = "";
        for part in inner.split(';') {
            if let Some(v) = part.strip_prefix("Male=") {
                male = v;
            } else if let Some(v) = part.strip_prefix("Female=") {
                female = v;
            }
        }
        if male == female {
            out.push_str(male);
        } else {
            out.push_str(&format!("{male}/{female}"));
        }
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out
}

fn tidy(s: &str) -> String {
    // Destaques vazios ou colados e espaços sobrando.
    let mut s = s.replace("****", "").replace("** **", " ");
    while s.contains("\n\n\n") {
        s = s.replace("\n\n\n", "\n\n");
    }
    s.lines().map(str::trim_end).collect::<Vec<_>>().join("\n").trim().to_string()
}

/// Remove todo o markup (para textos curtos sem destaque).
pub fn plain(input: &str) -> String {
    rich(input).replace("**", "")
}

/// As frases de uma descrição do jogo que mandam **segurar** o botão deste comando, sem markup.
/// Vazio não quer dizer que segurar não faz nada, e sim que o texto não diz.
pub fn holds(description: &str, c: Cmd) -> Vec<String> {
    const VERBS: [&str; 5] = ["segure ", "segurar ", "segurando ", "pressionado ", "pressionada "];
    const BUTTONS: [(Cmd, &str); 7] = [
        (Cmd::Attack, "atq básico"),
        (Cmd::Attack, "atq normal"),
        (Cmd::Attack, "ataque básico"),
        (Cmd::Attack, "ataque normal"),
        (Cmd::Resonance, "habilidade de ressonância"),
        (Cmd::Liberation, "liberação de ressonância"),
        (Cmd::Jump, "pular"),
    ];
    /// O botão vem logo depois do verbo ("segure o botão de ATQ Básico"); mais longe, é outro
    /// assunto.
    const NEAR: usize = 32;
    let asks = |s: &str| {
        let s = s.to_lowercase();
        VERBS.iter().flat_map(|v| s.match_indices(v)).any(|(i, v)| {
            let tail = &s[i + v.len()..];
            BUTTONS.iter().filter_map(|(c, b)| Some((tail.find(b).filter(|k| *k <= NEAR)?, *c))).min_by_key(|x| x.0).is_some_and(|x| x.1 == c)
        })
    };
    let text = crate::nanoka::filled(&description.replace("**", ""), &[]);
    let mut out: Vec<String> = Vec::new();
    for s in text.lines().flat_map(sentences).filter(|s| asks(s)) {
        let s = s.trim_start_matches(['-', '·', ' ']).trim_end().to_owned();
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

/// As frases de uma linha. Ponto depois de uma ou duas letras é abreviação ("Mk. II").
fn sentences(line: &str) -> Vec<&str> {
    let (mut out, mut from) = (Vec::new(), 0);
    for (i, _) in line.match_indices(". ") {
        let word = line[..i].rsplit(' ').next().unwrap_or("");
        if word.chars().count() > 2 {
            out.push(&line[from..=i]);
            from = i + 2;
        }
    }
    out.push(&line[from..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acha_a_frase_que_manda_segurar_o_botao() {
        let t = "**Golpe**\n\nCausa dano. Segure o **Botão de ATQ Básico** para carregar; ao soltar, ataca.\n- Ao segurar a **Habilidade de Ressonância** no modo Mk. II, salta. Depois, {Cus:Ipt,Touch=toque PC=pressione Gamepad=pressione} ATQ Básico.\nPode segurar até 4 de Energia.";
        assert_eq!(holds(t, Cmd::Attack), vec!["Segure o Botão de ATQ Básico para carregar; ao soltar, ataca."]);
        assert_eq!(holds(t, Cmd::Resonance), vec!["Ao segurar a Habilidade de Ressonância no modo Mk. II, salta."]);
        assert!(holds(t, Cmd::Liberation).is_empty());
    }

    #[test]
    fn destaques_quebras_e_genero() {
        let src = r#"<span class="font-bold text-3xl" style="color:aliceblue;">ATQ Básico</span></span><br><br>Causa <span style="color:#f8e56cff;">Dano Fotônico</span> na <te href=850109>Costa Negra</te>. {Male=bem-vindo;Female=boa-vinda}<size=10> </size>"#;
        assert_eq!(rich(src), "**ATQ Básico**\n\nCausa **Dano Fotônico** na **Costa Negra**. bem-vindo/boa-vinda");
        assert_eq!(plain("<te href=1>X</te> y"), "X y");
    }

    #[test]
    fn substitui_placeholder_do_jogador() {
        assert_eq!(rich("Feliz aniversário, {PlayerName}."), "Feliz aniversário, Rover.");
    }
}
