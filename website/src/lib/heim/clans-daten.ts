// Clanseiten im Vereinsheim (Lauf vereinsheim-rest/clans, 21.12.2026): reine Regeln für
// die Wimpelwand (/coc|cr|bs/clans) und die Aufstellung auf den Detailseiten.
// Nur typentfernbares TypeScript, geprüft von tests/clans-heim.test.ts (node --test).

export type ClanSpiel = 'coc' | 'cr' | 'bs';

/** Plätze je Clan bzw. Club im Spiel. */
export const PLAETZE: Record<ClanSpiel, number> = { coc: 50, cr: 50, bs: 30 };

// ---------------------------------------------------------------- Aufstellung
export type Rang = 'anfuehrer' | 'vize' | 'aelteste' | 'mitglieder';

export const RANG_TITEL: Record<Rang, string> = {
    anfuehrer: 'Anführer',
    vize: 'Vize-Anführer',
    aelteste: 'Älteste',
    mitglieder: 'Mitglieder',
};
const RANG_REIHE: Rang[] = ['anfuehrer', 'vize', 'aelteste', 'mitglieder'];

/**
 * In welche Reihe der Aufstellung ein Spieler gehört. Dieselben Regeln wie
 * getRoleDisplay in roleUtils.ts: CoC nennt den Ältesten „admin“, in CR/BS ist
 * „admin“ dagegen die Platzhalter-Marke des Bots und zählt als Mitglied.
 */
export function rangVon(rolle: string | null | undefined, spiel: ClanSpiel): Rang {
    switch ((rolle ?? '').toLowerCase()) {
        case 'leader':
        case 'president':
            return 'anfuehrer';
        case 'coleader':
        case 'vicepresident':
        case 'copresident':
        case 'hiddencoleader':
            return 'vize';
        case 'elder':
        case 'senior':
            return 'aelteste';
        case 'admin':
            return spiel === 'coc' ? 'aelteste' : 'mitglieder';
        default:
            return 'mitglieder';
    }
}

export interface Reihe<T> {
    rang: Rang;
    titel: string;
    liste: T[];
}

/** Spieler nach Rang gegliedert; Reihenfolge innerhalb einer Reihe bleibt, leere Reihen fallen weg. */
export function aufstellung<T extends { role?: string | null }>(spieler: T[], spiel: ClanSpiel): Reihe<T>[] {
    const reihen = new Map<Rang, T[]>(RANG_REIHE.map((r) => [r, []]));
    for (const s of spieler) reihen.get(rangVon(s.role, spiel))!.push(s);
    return RANG_REIHE.filter((r) => reihen.get(r)!.length > 0).map((r) => ({
        rang: r,
        titel: RANG_TITEL[r],
        liste: reihen.get(r)!,
    }));
}

// ---------------------------------------------------------------- Wimpelwand
/** „5 frei“, „1 frei“ oder „voll“; ohne Zahl leer. */
export function freiWort(mitglieder: number | null, plaetze: number): string {
    if (mitglieder === null) return '';
    const frei = plaetze - mitglieder;
    return frei <= 0 ? 'voll' : `${frei} frei`;
}

/** Bedingung auf dem Wimpel: CoC nach Rathaus, CR/BS nach Trophäen. */
export function bedingungWort(spiel: ClanSpiel, rathaus: number | null | undefined, trophaeen: number | null | undefined): string {
    if (spiel === 'coc') return rathaus ? `ab Rathaus ${rathaus}` : 'jedes Rathaus';
    return trophaeen ? `ab ${trophaeen.toLocaleString('de-DE')} Pok.` : 'ohne Pokalgrenze';
}

export interface ClanGruppe<T> {
    titel: string;
    text: string;
    liste: T[];
}

/**
 * Die Gruppen der Clanliste, wie es sie schon gab: CoC nach F2P / Extra / Normal
 * (am Namen erkannt), CR und BS je eine Gruppe. Leere Gruppen fallen weg.
 */
export function clanGruppen<T extends { nameDB?: string | null }>(clans: T[], spiel: ClanSpiel): ClanGruppe<T>[] {
    if (spiel !== 'coc') {
        return [
            spiel === 'bs'
                ? { titel: 'Brawl Stars Clubs', text: 'Unsere Clubs in Brawl Stars. Tritt einem Club bei und sammelt gemeinsam Trophäen!', liste: clans }
                : { titel: 'Clash Royale Clans', text: 'Unsere Clans in Clash Royale. Tritt einem Clan bei und kämpfe gemeinsam!', liste: clans },
        ].filter((g) => g.liste.length > 0);
    }
    const gross = (c: T) => (c.nameDB || '').toUpperCase();
    const f2p = clans.filter((c) => gross(c).includes('F2P'));
    const extra = clans.filter((c) => !f2p.includes(c) && (gross(c).includes('GP') || gross(c).includes('ANTHRAZIT')));
    const normal = clans.filter((c) => !f2p.includes(c) && !extra.includes(c));
    return [
        {
            titel: 'F2P Clans',
            text: 'Unsere Free-to-Play Clans in Clash of Clans. Free-to-Play heißt, dass kein Cent in einen Account investiert wurde.',
            liste: f2p,
        },
        {
            titel: 'Extra Clans',
            text: 'LOST GP ist eine Option zwischen einem F2P Clan und einem normalen Clan. Hier sind Goldpässe und Eventpässe erlaubt. Anthrazit dient hauptsächlich für 2. Accounts.',
            liste: extra,
        },
        {
            titel: 'Normale Clans',
            text: 'In diesen Clans sind alle Spieler willkommen. LOST 3 ist unser Push-Clan und versucht jede Saison Spitzenergebnisse zu erzielen.',
            liste: normal,
        },
    ].filter((g) => g.liste.length > 0);
}

/** Satz für den Seitenkopf aus echten Zahlen: Clans, Mitglieder, freie Plätze. */
export function wandSatz(anzahl: number, einheit: string, mitglieder: number[], plaetze: number): { clans: string; leute: string | null; frei: string | null } {
    const leute = mitglieder.reduce((a, b) => a + b, 0);
    const frei = mitglieder.reduce((a, b) => a + Math.max(0, plaetze - b), 0);
    return {
        clans: `${anzahl} ${anzahl === 1 ? einheit.replace(/s$/, '') : einheit}`,
        leute: mitglieder.length ? `${leute.toLocaleString('de-DE')} Mitglieder` : null,
        frei: mitglieder.length ? `${frei} ${frei === 1 ? 'Platz' : 'Plätze'} frei` : null,
    };
}
