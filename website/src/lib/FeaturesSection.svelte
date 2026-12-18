<script lang="ts">
    // Events des Monats, wie auf der statischen Startseite (Quelle baue.py:
    // Saisonkalender). Die Bildprops bleiben für App.svelte erhalten, die
    // Plakate liegen aber unter /bilder/.
    export let theme: 'dark' | 'light' = 'dark';
    export let kothImage: string = '';
    export let pushEventImage: string = '';
    export let bigFarmImage: string = '';
    export let twoVtwoImage: string = '';

    // Saisonkalender als Regeln (Max, Orga-Chat 28.10.: „alles kommt jeden Monat wieder“).
    // Dieselben Regeln stehen in website-neu/baue.py (Seite /events) – bei Änderungen beide nachziehen.
    type Termin = [string, string, string, Date | null, Date | null];
    const tag = (j: number, m: number, d: number) => new Date(j, m, d);
    const plus = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
    // m ist 0-basiert; letzter Montag des Monats
    function letzterMontag(j: number, m: number) {
        const t = tag(j, m + 1, 0);
        return plus(t, -((t.getDay() + 6) % 7));
    }
    function kalender(h: Date): Termin[] {
        const j = h.getFullYear(), m = h.getMonth();
        const erster = tag(j, m, 1);
        // Legend-Saison: letzter Montag des Vormonats bis zum Tag vor dem letzten Montag dieses Monats
        let pdVon = letzterMontag(m === 0 ? j - 1 : j, m === 0 ? 11 : m - 1);
        let pdBis = plus(letzterMontag(j, m), -1);
        if (h > pdBis) {
            // ab dem letzten Montag läuft schon die nächste Saison – nicht bis Monatsende „vorbei“ zeigen
            pdVon = letzterMontag(j, m);
            pdBis = plus(letzterMontag(m === 11 ? j + 1 : j, m === 11 ? 0 : m + 1), -1);
        }
        const thVon = plus(erster, ((8 - erster.getDay()) % 7) + 14); // dritter Montag
        return [
            ['cwl', 'CWL', 'Clankriegsliga · alle Clans', erster, tag(j, m, 11)],
            ['1v1', '1v1-Event', 'Monatliches Turnier', erster, tag(j, m + 1, 0)],
            ['perfect', 'Perfect Day Battle', 'Legend-Liga 1', pdVon, pdBis],
            ['trophy', 'Trophy Hunt', 'Legend-Liga 2', thVon, plus(thVon, 6)],
            ['spieleabend', 'Spieleabend', 'Im Discord', null, null],
        ];
    }
    const HEUTE = new Date();
    HEUTE.setHours(0, 0, 0, 0);
    const KALENDER = kalender(HEUTE);
    export const anzahl = KALENDER.length;

    const p2 = (n: number) => String(n).padStart(2, '0');
    const kurz = (d: Date) => `${p2(d.getDate())}.${p2(d.getMonth() + 1)}.`;
    function stand(v: Date | null, b: Date | null) {
        if (!v || !b) return { text: 'Jeden Samstag', laeuft: false };
        if (v <= HEUTE && HEUTE <= b) return { text: 'Läuft', laeuft: true };
        const tage = Math.round((v.getTime() - HEUTE.getTime()) / 864e5);
        if (tage > 0) return { text: tage > 1 ? `in ${tage} Tagen` : 'morgen', laeuft: false };
        return { text: 'vorbei', laeuft: false };
    }
</script>

<section class="abschnitt" id="events">
    <div class="abschnitt-kopf">
        <h2 class="d">Diesen Monat</h2>
        <a class="textlink" href="/events">Alle Events <svg class="pf" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10M9 4l4 4-4 4" stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg></a>
    </div>
    <div class="liste">
        {#each KALENDER as [bild, name, unter, von, bis]}
            {@const st = stand(von, bis)}
            <div class="termin">
                <img src={'/bilder/ev-' + bild + '.png'} alt="" width="52" height="52" loading="lazy" />
                <div>
                    <div class="name">{name}</div>
                    <div class="unter">{unter}</div>
                </div>
                <span class="mono zeit">{von && bis ? `${kurz(von)} – ${kurz(bis)}` : 'Sa · 20:00'}</span>
                <span class="stand" class:laeuft={st.laeuft}>{st.text}</span>
            </div>
        {/each}
    </div>
</section>

<section class="band">
    <h2 class="d">Lost<span class="eis">SMP</span> 2026</h2>
    <div class="seite">
        <p>
            Unser eigener Survival-Server, ab Freitag 18 Uhr kostenlos. Mit Discord
            anmelden, Minecraft-Namen eintragen, und du stehst auf der Whitelist.
        </p>
        <a class="knopf" href="/minecraft">Zum LostSMP <svg class="pf" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10M9 4l4 4-4 4" stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg></a>
    </div>
</section>
