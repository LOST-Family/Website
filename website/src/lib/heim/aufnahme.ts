// Aufnahmebedingungen der CoC-Clans (29.12.2026): die echten aus der Übersicht im Bewerbungs-Discord,
// nie `requiredTownhallLevel` aus dem Spiel – das steht absichtlich niedriger, damit Zweitaccounts der
// Mitglieder reinkommen. Die Datei schreibt ein Skript auf dem Server stündlich aus der Nachricht
// (werkzeug/aufnahme-bedingungen.py). Fehlt sie oder ein Clan darin, zeigt die Website keine Bedingung.
// Nur typentfernbares TypeScript, geprüft von tests/aufnahme.test.ts (node --test).

export const AUFNAHME_DATEI = '/daten/aufnahme-bedingungen.json';

/** Clan-Tag (mit #) → Satz, z. B. „ab Rathaus 17“ */
export type Aufnahme = Record<string, string>;

/** Nur kurze Sätze aus Buchstaben, Ziffern und , & / – alles andere fällt weg. */
export function leseAufnahme(d: any): Aufnahme {
    const erg: Aufnahme = {};
    const clans = d?.clans;
    if (!clans || typeof clans !== 'object') return erg;
    for (const [tag, satz] of Object.entries(clans)) {
        if (/^#[0-9A-Z]{3,12}$/.test(tag) && typeof satz === 'string' && /^[\p{L}\d ,&/]{1,40}$/u.test(satz)) erg[tag] = satz;
    }
    return erg;
}

/** Wirft nie; ohne Datei ist die Liste leer (nginx liefert dann die Einstiegsseite, kein JSON). */
export async function ladeAufnahme(): Promise<Aufnahme> {
    try {
        const r = await fetch(AUFNAHME_DATEI, { cache: 'no-cache' });
        return r.ok ? leseAufnahme(await r.json()) : {};
    } catch {
        return {};
    }
}
