// CWL-Seite „Spielplan“: die reinen Regeln aus src/lib/heim/cwl-daten.ts.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ligaKurz, saisonName, spalten, trend, bilanz, anzahl, anker } from '../src/lib/heim/cwl-daten.ts';

const st = (season: string, league_id: number | null, league_name: string | null = null, rank: number | null = null) => ({ season, league_id, league_name, rank });

test('Liganamen werden kurz, ohne etwas zu verlieren', () => {
    assert.equal(ligaKurz('Champion League III'), 'Champion III');
    assert.equal(ligaKurz('Legend League'), 'Legend');
    assert.equal(ligaKurz('Master League I'), 'Master I');
    assert.equal(ligaKurz('Unranked'), 'ohne Liga');
    assert.equal(ligaKurz(null), 'ohne Liga');
});

test('Saisonnamen auf Deutsch', () => {
    assert.deepEqual(saisonName('2026-12'), { kurz: 'Dez.', lang: 'Dezember 2026', monat: 'Dezember', jahr: '2026' });
    assert.equal(saisonName('2026-05').kurz, 'Mai');
    assert.equal(saisonName('2026-06').kurz, 'Juni');
    assert.equal(saisonName('2026-07').kurz, 'Juli');
    assert.equal(saisonName('2026-03').kurz, 'März');
    assert.equal(saisonName('kaputt').lang, 'kaputt');
});

test('Spalten: neueste fünf Saisons über alle Clans', () => {
    const a = [st('2026-12', 1), st('2026-11', 1), st('2026-10', 1)];
    const b = [st('2026-11', 1), st('2026-10', 1), st('2026-09', 1), st('2026-08', 1), st('2026-07', 1), st('2026-06', 1)];
    assert.deepEqual(spalten([a, b]), ['2026-12', '2026-11', '2026-10', '2026-09', '2026-08']);
    assert.deepEqual(spalten([]), []);
});

test('Trend und Bilanz', () => {
    assert.equal(trend([st('2026-12', 48000020), st('2026-11', 48000019)]), 'auf');
    assert.equal(trend([st('2026-12', 48000018), st('2026-11', 48000019)]), 'ab');
    assert.equal(trend([st('2026-12', 48000018), st('2026-11', 48000018)]), 'gleich');
    assert.equal(trend([st('2026-12', 48000018)]), null);
    assert.equal(trend([st('2026-12', null), st('2026-11', 3)]), null);
    assert.deepEqual(
        bilanz([
            [st('a', 3), st('b', 2)],
            [st('a', 2), st('b', 3)],
            [st('a', 3), st('b', 2)],
            [st('a', 3)],
        ]),
        { auf: 2, ab: 1 },
    );
});

test('Zahlwörter und Anker', () => {
    assert.equal(anzahl(1, 'Clan', 'Clans'), '1 Clan');
    assert.equal(anzahl(29, 'Clan', 'Clans'), '29 Clans');
    assert.equal(anker('#2YUPV0UYC'), 'familie-2YUPV0UYC');
});
