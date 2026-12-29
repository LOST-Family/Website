// Startseite „Vereinsheim“: die reinen Regeln aus src/lib/heim/daten.ts.
// Aufruf: node --test tests/   (im Ordner website)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import {
    kalender,
    stand,
    tageszeile,
    leiter,
    LEITER,
    ligaIconSchluessel,
    serienClan,
    bedingung,
    freiText,
    spielZeile,
    wappen,
    waehleRanglisten,
    datumLang,
    zeitraum,
} from '../src/lib/heim/daten.ts';
import type { Clan } from '../src/lib/heim/daten.ts';

const tag = (j: number, m: number, d: number) => new Date(j, m - 1, d);
const kurz = (d: Date) => `${d.getDate()}.${d.getMonth() + 1}.`;

function clan(name: string, liga: string | null, serie: number | null = null): Clan {
    return {
        typ: 'coc', name, tag: '#' + name.replace(/\W/g, ''), wappen: null, mitglieder: 40, kapazitaet: 50, frei: 10,
        aufnahme: 'ab Rathaus 16', pokaleAb: null, liga, serie, pfad: 'coc/clan/X',
    };
}

test('Kalender Dezember 2026: Trophy Hunt am dritten Montag, CWL nach dem 11. schon die nächste', () => {
    const h = tag(2026, 12, 21);
    const k = Object.fromEntries(kalender(h).map((t) => [t.id, t]));
    assert.equal(kurz(k.trophy.von), '21.12.');
    assert.equal(kurz(k.trophy.bis), '27.12.');
    assert.equal(kurz(k.cwl.von), '1.1.');
    assert.equal(k.cwl.von.getFullYear(), 2027);
    assert.equal(kurz(k.cwl.bis), '11.1.');
    assert.equal(kurz(k.perfect.von), '30.11.');
    assert.equal(kurz(k.perfect.bis), '27.12.');
    assert.equal(kurz(k['1v1'].bis), '31.12.');
    assert.equal(kurz(k.spieleabend.von), '26.12.'); // nächster Samstag
});

test('Kalender: am 1. bis 11. ist die laufende CWL dran', () => {
    const k = kalender(tag(2027, 1, 5)).find((t) => t.id === 'cwl')!;
    assert.equal(kurz(k.von), '1.1.');
    assert.equal(stand(k, tag(2027, 1, 5)).text, 'noch 6 Tage');
    assert.equal(stand(k, tag(2027, 1, 11)).text, 'letzter Tag');
});

test('Kalender: ab dem letzten Montag gilt schon die nächste Legend-Saison', () => {
    // letzter Montag im Dezember 2026 ist der 28.
    const k = kalender(tag(2026, 12, 29)).find((t) => t.id === 'perfect')!;
    assert.equal(kurz(k.von), '28.12.');
    assert.equal(k.bis > k.von, true);
    assert.equal(stand(k, tag(2026, 12, 29)).laeuft, true);
});

test('Stand: morgen, in n Tagen, vorbei, Samstag heute', () => {
    const ev = { id: 'trophy' as const, name: 'Trophy Hunt', unter: '', von: tag(2026, 12, 21), bis: tag(2026, 12, 27) };
    assert.equal(stand(ev, tag(2026, 12, 20)).text, 'morgen');
    assert.equal(stand(ev, tag(2026, 12, 18)).text, 'in 3 Tagen');
    assert.equal(stand(ev, tag(2026, 12, 28)).vorbei, true);
    assert.equal(stand(ev, tag(2026, 12, 26)).text, 'noch 1 Tag');
    const sa = kalender(tag(2026, 12, 26)).find((t) => t.id === 'spieleabend')!;
    assert.equal(stand(sa, tag(2026, 12, 26)).text, 'heute, 20 Uhr');
});

test('Tageszeile: ein Satz aus dem echten Kalender, an acht Tagen', () => {
    const erwartet: [Date, string][] = [
        [tag(2026, 12, 21), 'Heute beginnt die Trophy Hunt.'],
        [tag(2026, 12, 27), 'Heute ist der letzte Tag für das Perfect Day Battle und die Trophy Hunt.'],
        [tag(2026, 12, 26), 'Heute Abend ist Spieleabend im Discord, um 20 Uhr.'],
        [tag(2026, 12, 22), 'Das Perfect Day Battle läuft, noch 5 Tage.'],
        [tag(2027, 1, 1), 'Heute beginnen die CWL und das 1v1-Event.'],
        [tag(2027, 1, 11), 'Heute ist der letzte Tag für die CWL.'],
        [tag(2026, 12, 14), 'Das Perfect Day Battle läuft, noch 13 Tage.'],
        [tag(2027, 1, 13), 'Das Perfect Day Battle läuft, noch 11 Tage.'],
    ];
    for (const [h, satz] of erwartet) assert.equal(tageszeile(h), satz, h.toDateString());
});

test('Tageszeile: nie ein Gedankenstrich und immer ein ganzer Satz', () => {
    for (let d = 0; d < 400; d++) {
        const h = tag(2026, 1, 1 + d);
        const s = tageszeile(h);
        assert.ok(/^[A-ZÄÖÜ].*\.$/.test(s), `${h.toDateString()}: ${s}`);
        assert.ok(!/[–—]/.test(s), s);
    }
});

test('Datum lang und Zeitraum', () => {
    assert.equal(datumLang(tag(2026, 12, 21)), 'Montag, 21. Dezember');
    const k = kalender(tag(2026, 12, 21));
    assert.equal(zeitraum(k.find((t) => t.id === 'trophy')!), '21.12. bis 27.12.');
    assert.equal(zeitraum(k.find((t) => t.id === 'spieleabend')!), 'Samstag, 20 Uhr');
});

test('Ligaleiter: von der besten bis zur schlechtesten besetzten Liga, leere Stufen bleiben stehen', () => {
    const st = leiter([
        clan('LOST 3', 'Legend League', 70),
        clan('LOST 4', 'Titan League II'),
        clan('LOST 8', 'Master League III'),
        clan('LOST 6', 'Champion League I'),
        clan('Ohne', null),
        clan('Unranked', 'Unranked'),
    ]);
    assert.deepEqual(st.map((s) => s.liga), [
        'Legend League', 'Titan League I', 'Titan League II', 'Titan League III',
        'Champion League I', 'Champion League II', 'Champion League III',
        'Master League I', 'Master League II', 'Master League III',
    ]);
    assert.deepEqual(st.map((s) => s.clans.length), [1, 0, 1, 0, 1, 0, 0, 0, 0, 1]);
    assert.deepEqual(leiter([clan('Ohne', null)]), []);
});

test('Ligaleiter: für jede Stufe gibt es das Icon in assets', () => {
    for (const l of LEITER) {
        const k = ligaIconSchluessel(l);
        assert.ok(k, l);
        const datei = fileURLToPath(new URL(`../src/assets/Clash Of Clans/CWL Leagues/Icon_HV_CWL_${k}.png`, import.meta.url));
        assert.ok(existsSync(datei), `${l} → ${datei}`);
    }
});

test('Abzeichen: nur ein Clan, die längste Serie ab 10', () => {
    assert.equal(serienClan([clan('A', 'Legend League', 9)]), null);
    assert.equal(serienClan([clan('A', 'Legend League', 12), clan('B', 'Titan League I', 70), clan('C', null, 30)])?.name, 'B');
});

test('Wimpeltexte', () => {
    assert.equal(bedingung({ typ: 'coc', aufnahme: 'Rathaus 9 bis 15', pokaleAb: 5000 }), 'Rathaus 9 bis 15');
    assert.equal(bedingung({ typ: 'coc', aufnahme: null, pokaleAb: 5000 }), null);
    assert.equal(bedingung({ typ: 'bs', aufnahme: null, pokaleAb: 90000 }), 'ab 90.000 Pok.');
    assert.equal(bedingung({ typ: 'cr', aufnahme: null, pokaleAb: null }), null);
    assert.equal(freiText(0), 'voll');
    assert.equal(freiText(-3), 'voll');
    assert.equal(freiText(1), '1 frei');
    assert.equal(freiText(null), '');
    assert.equal(spielZeile({ einheit: 'Clans', clans: [{ frei: 1 }, { frei: 0 }, { frei: null }] }), '3 Clans, 1 Platz frei');
    assert.equal(spielZeile({ einheit: 'Clubs', clans: [{ frei: 6 }, { frei: 13 }] }), '2 Clubs, 19 Plätze frei');
});

test('Wappen: CoC in passender Größe, andere unverändert', () => {
    const w = wappen('https://api-assets.clashofclans.com/badges/512/abc.png', 200)!;
    assert.equal(w.src, 'https://api-assets.clashofclans.com/badges/200/abc.png');
    assert.match(w.srcset!, /70\/abc\.png 70w/);
    assert.deepEqual(wappen('https://cdn.brawlify.com/club-badges/regular/8000055.png'), { src: 'https://cdn.brawlify.com/club-badges/regular/8000055.png' });
    assert.equal(wappen(null), null);
});

test('Bestenliste: drei Listen, je drei Plätze, fehlende fallen weg', () => {
    const e = (n: number) => Array.from({ length: n }, (_, i) => ({ platz: i + 1, name: 'S' + i, formatiert: String(i), wert: i }));
    const r = waehleRanglisten({ ranglisten: { spielzeit: { eintraege: e(10) }, bloecke_abgebaut: { eintraege: [] }, distanz_zu_fuss: { eintraege: e(2) } } })!;
    assert.deepEqual(r.map((l) => [l.titel, l.eintraege.length]), [['Meiste Spielzeit', 3], ['Weiteste Strecke zu Fuß', 2]]);
    assert.equal(waehleRanglisten({}), null);
    assert.equal(waehleRanglisten({ ranglisten: {} }), null);
});
