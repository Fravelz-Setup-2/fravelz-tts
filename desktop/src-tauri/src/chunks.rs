//! Parte el guion en fragmentos que un modelo local lee sin recortarlos:
//! Chatterbox se detiene a los 40 segundos y Kokoro a los 510 fonemas.

use serde::Serialize;

pub const MAX_CHARS: usize = 280;

const PARAGRAPH_PAUSE_MS: u32 = 350;
const SENTENCE_PAUSE_MS: u32 = 120;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chunk {
    pub text: String,
    /// Silencio que va detrás.
    pub pause_ms: u32,
}

fn ends_with_any(word: &str, marks: &str) -> bool {
    word.trim_end_matches(['»', '"', '”', ')', '\'', '’'])
        .ends_with(|c| marks.contains(c))
}

/// Corta por párrafos y, si no caben, por la última frase, la última coma o la
/// última palabra que quepa. No pierde ni cambia ninguna palabra.
pub fn split(text: &str, max: usize) -> Vec<Chunk> {
    let mut chunks: Vec<Chunk> = Vec::new();
    for paragraph in text.lines().filter(|line| !line.trim().is_empty()) {
        let mut words: Vec<String> = Vec::new();
        let mut length = 0;
        for word in paragraph.split_whitespace().flat_map(|w| pieces(w, max)) {
            let size = word.chars().count();
            while !words.is_empty() && length + 1 + size > max {
                let last = |marks| words.iter().rposition(|w| ends_with_any(w, marks));
                let (end, pause_ms) = match (last(".!?…"), last(",;:—")) {
                    (Some(end), _) => (end + 1, SENTENCE_PAUSE_MS),
                    (None, Some(end)) => (end + 1, 0),
                    (None, None) => (words.len(), 0),
                };
                let text = words.drain(..end).collect::<Vec<_>>().join(" ");
                chunks.push(Chunk { text, pause_ms });
                length = joined_length(&words);
            }
            length += size + usize::from(!words.is_empty());
            words.push(word);
        }
        chunks.push(Chunk {
            text: words.join(" "),
            pause_ms: PARAGRAPH_PAUSE_MS,
        });
    }
    if let Some(last) = chunks.last_mut() {
        last.pause_ms = 0;
    }
    chunks
}

fn joined_length(words: &[String]) -> usize {
    let letters: usize = words.iter().map(|word| word.chars().count()).sum();
    letters + words.len().saturating_sub(1)
}

/// Una «palabra» que no cabe entera, como una URL larga, se corta a lo bruto.
fn pieces(word: &str, max: usize) -> Vec<String> {
    let letters: Vec<char> = word.chars().collect();
    letters
        .chunks(max)
        .map(|part| part.iter().collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(text: &str, max: usize) -> Vec<String> {
        split(text, max).into_iter().map(|c| c.text).collect()
    }

    #[test]
    fn un_guion_corto_va_entero_y_sin_silencio_final() {
        assert_eq!(
            split("  Hola.  ¿Qué tal? ", 280),
            [Chunk {
                text: "Hola. ¿Qué tal?".into(),
                pause_ms: 0
            }]
        );
        assert_eq!(split(" \n ", 280), []);
    }

    #[test]
    fn corta_por_parrafo_frase_coma_y_palabra_en_ese_orden() {
        let chunks = split("Título\n\nUna frase. Otra frase, larga y sin fin", 20);
        let pauses: Vec<_> = chunks.iter().map(|c| c.pause_ms).collect();
        assert_eq!(
            texts("Título\n\nUna frase. Otra frase, larga y sin fin", 20),
            ["Título", "Una frase.", "Otra frase,", "larga y sin fin"]
        );
        assert_eq!(pauses, [350, 120, 0, 0]);
        // El punto de un decimal no termina la frase; la comilla de cierre no la oculta.
        assert_eq!(texts("Vale 3.5 euros hoy", 12), ["Vale 3.5", "euros hoy"]);
        assert_eq!(
            texts("«Dice que no.» Y se va", 18),
            ["«Dice que no.»", "Y se va"]
        );
    }

    #[test]
    fn ningun_fragmento_pasa_del_maximo_ni_se_pierde_texto() {
        let text = format!(
            "{} {}. Fin, ya. {}",
            "palabra ".repeat(90),
            "ñ".repeat(700),
            "Una frase cualquiera. ".repeat(40)
        );
        let parts = texts(&text, MAX_CHARS);
        assert!(
            parts
                .iter()
                .all(|p| (1..=MAX_CHARS).contains(&p.chars().count()))
        );
        let plain = |s: &str| s.split_whitespace().collect::<String>();
        assert_eq!(plain(&parts.concat()), plain(&text));
    }
}
