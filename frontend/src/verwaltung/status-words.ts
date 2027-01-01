// One word per state of a person (card A4AC80AD). The server reads the same file (`src/status_words.rs`).
import words from './status-words.json';

export const statusWords = words;
/** Stored status to word; „ohne“ is the stored form of „none“. Unknown values stay as they are. */
export const statusWord = (status: string) => (words as Record<string, string>)[status === 'ohne' ? 'none' : status] ?? status;
/** The same word where it starts a line. */
export const capitalized = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);
