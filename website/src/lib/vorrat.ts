// Sitzungs-Vorrat für Listen (Lauf ui-gefuehl, 21.12.2026): Was einmal geladen wurde, steht beim
// nächsten Öffnen sofort da und wird im Hintergrund frisch geholt („stale-while-revalidate“).
// Nur im Speicher des Tabs, nichts in localStorage – Neuladen der Seite fängt leer an.
const speicher = new Map<string, unknown>();

export function vorrat<T>(schluessel: string): T | undefined {
    return speicher.get(schluessel) as T | undefined;
}

export function merke<T>(schluessel: string, wert: T): T {
    speicher.set(schluessel, wert);
    return wert;
}
