// Mitgliederzahl eines Clans für „x/50 · Plätze frei“.
//
// Seit 10.12.2026 zählt das, was das Spiel sagt: Das Backend hängt
// `mitgliederImSpiel` aus dem Supercell-Zwischenspeicher an jeden Eintrag der
// Clanliste. Die Mitgliederliste des Bots (members-lite) taugt dafür nicht –
// sie wird von Hand gepflegt, führt im CWL-Monat alle in den CWL-Ablegern mit
// und bemerkt keinen Austritt (LOST 5: Bot 54, Spiel 43 → „54/50 · Voll“).

/** Zahl aus der Clanliste, oder null, wenn das Backend (noch) keine kennt. */
export function zahlImSpiel(clan: unknown): number | null {
    const n = (clan as { mitgliederImSpiel?: unknown } | null)?.mitgliederImSpiel;
    return typeof n === 'number' && Number.isFinite(n) && n >= 0 ? n : null;
}

/**
 * Rückfall auf die Bot-Liste, solange der Supercell-Speicher für einen Clan
 * leer ist: sichtbare Einträge (ohne versteckte Vize, ohne NOTINCLAN).
 */
export function zahlAusBotliste(liste: unknown): number | null {
    if (!Array.isArray(liste)) return null;
    return liste.filter(
        (p: any) =>
            p && p.tag && !p.isHidden && String(p.roleInClan || '').toUpperCase() !== 'NOTINCLAN',
    ).length;
}
