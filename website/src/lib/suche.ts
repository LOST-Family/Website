// Großzügige Suche in Spielerlisten (Lauf ui-gefuehl, 21.12.2026; DESIGN.md „Postel“):
// Leerzeichen, Groß/klein, Tag mit oder ohne #, und ein O statt der Null im Tag
// (Supercell-Tags enthalten nie den Buchstaben O, aber oft eine 0) – alles findet.

/** Für Namen: klein, Leerzeichen zusammengezogen, außen ohne. */
export function normText(s: string | null | undefined): string {
    return (s ?? '').toLocaleLowerCase('de-DE').replace(/\s+/g, ' ').trim();
}

/** Für Tags: groß, ohne #, ohne Leerzeichen, O → 0. */
export function normTag(s: string | null | undefined): string {
    return (s ?? '').toUpperCase().replace(/[#\s]/g, '').replace(/O/g, '0');
}

/** Passt ein Eintrag zur Sucheingabe? Leere Eingabe passt immer. */
export function passtZurSuche(name: string | null | undefined, tag: string | null | undefined, eingabe: string): boolean {
    const q = normText(eingabe);
    if (!q) return true;
    if (normText(name).includes(q)) return true;
    const t = normTag(eingabe);
    return t.length > 0 && normTag(tag).includes(t);
}

/** Discord-ID aus Eingabe ziehen: nimmt auch eine Erwähnung <@123…> oder <@!123…> und Leerzeichen. */
export function discordIdAus(eingabe: string): string {
    const s = eingabe.trim();
    const m = s.match(/^<@!?(\d+)>$/);
    return (m ? m[1] : s).replace(/\s+/g, '');
}
