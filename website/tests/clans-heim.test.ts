// Clanseiten im Vereinsheim: die reinen Regeln aus src/lib/heim/clans-daten.ts.
// Aufruf: node --test tests/   (im Ordner website)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { rangVon, aufstellung, freiWort, bedingungWort, clanGruppen, wandSatz } from '../src/lib/heim/clans-daten.ts';

test('Rang: CoC-admin ist Ältester, in CR/BS Platzhalter (Mitglied)', () => {
    assert.equal(rangVon('admin', 'coc'), 'aelteste');
    assert.equal(rangVon('admin', 'cr'), 'mitglieder');
    assert.equal(rangVon('admin', 'bs'), 'mitglieder');
    assert.equal(rangVon('elder', 'cr'), 'aelteste');
    assert.equal(rangVon('senior', 'bs'), 'aelteste');
    assert.equal(rangVon('president', 'bs'), 'anfuehrer');
    assert.equal(rangVon('vicePresident', 'bs'), 'vize');
    assert.equal(rangVon('hiddencoleader', 'coc'), 'vize');
    assert.equal(rangVon('coLeader', 'coc'), 'vize');
    assert.equal(rangVon(undefined, 'coc'), 'mitglieder');
    assert.equal(rangVon('irgendwas', 'coc'), 'mitglieder');
});

test('Aufstellung: Reihenfolge Anführer → Mitglieder, leere Reihen weg, Ordnung innen bleibt', () => {
    const s = [
        { n: 'a', role: 'member' },
        { n: 'b', role: 'leader' },
        { n: 'c', role: 'admin' },
        { n: 'd', role: 'member' },
    ];
    const r = aufstellung(s, 'coc');
    assert.deepEqual(r.map((x) => x.titel), ['Anführer', 'Älteste', 'Mitglieder']);
    assert.deepEqual(r[2].liste.map((x) => x.n), ['a', 'd']);
    assert.deepEqual(aufstellung([], 'cr'), []);
});

test('Wimpeltexte: frei/voll und Bedingung', () => {
    assert.equal(freiWort(45, 50), '5 frei');
    assert.equal(freiWort(50, 50), 'voll');
    assert.equal(freiWort(54, 50), 'voll');
    assert.equal(freiWort(null, 50), '');
    assert.equal(bedingungWort('coc', 12, null), 'ab Rathaus 12');
    assert.equal(bedingungWort('coc', null, 5000), 'jedes Rathaus');
    assert.equal(bedingungWort('cr', null, 10000), 'ab 10.000 Pok.');
    assert.equal(bedingungWort('bs', null, 0), 'ohne Pokalgrenze');
});

test('Gruppen: CoC nach Namen, CR/BS eine Gruppe, leere weg', () => {
    const clans = ['LOST F2P', 'LOST F2P 2', 'LOST GP', 'LOST 3', 'LOST 8'].map((nameDB) => ({ nameDB }));
    const g = clanGruppen(clans, 'coc');
    assert.deepEqual(g.map((x) => [x.titel, x.liste.length]), [['F2P Clans', 2], ['Extra Clans', 1], ['Normale Clans', 2]]);
    assert.deepEqual(clanGruppen([{ nameDB: 'LOST 3' }], 'coc').map((x) => x.titel), ['Normale Clans']);
    assert.equal(clanGruppen([{ nameDB: 'LOST Family' }], 'bs')[0].titel, 'Brawl Stars Clubs');
    assert.deepEqual(clanGruppen([], 'cr'), []);
    // Kein Gedankenstrich im Erklärtext (DESIGN.md)
    for (const x of g) assert.ok(!/ – | — /.test(x.text), x.titel);
});

test('Kopfsatz: echte Zahlen, Einzahl', () => {
    assert.deepEqual(wandSatz(9, 'Clans', [49, 45, 50], 50), { clans: '9 Clans', leute: '144 Mitglieder', frei: '6 Plätze frei' });
    assert.deepEqual(wandSatz(1, 'Clubs', [29], 30), { clans: '1 Club', leute: '29 Mitglieder', frei: '1 Platz frei' });
    assert.equal(wandSatz(3, 'Clans', [], 50).leute, null);
});
