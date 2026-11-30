<script lang="ts">
    // Events des Monats, wie auf der statischen Startseite (Quelle baue.py:
    // Saisonkalender). Die Bildprops bleiben für App.svelte erhalten, die
    // Plakate liegen aber unter /bilder/.
    export let theme: 'dark' | 'light' = 'dark';
    export let kothImage: string = '';
    export let pushEventImage: string = '';
    export let bigFarmImage: string = '';
    export let twoVtwoImage: string = '';

    const JAHR = 2026;
    const KALENDER: [string, string, string, [number, number] | null, [number, number] | null][] = [
        ['cwl', 'CWL', 'Clankriegsliga · alle Clans', [1, 11], [11, 11]],
        ['1v1', '1v1-Event', 'Monatliches Turnier', [1, 11], [30, 11]],
        ['perfect', 'Perfect Day Battle', 'Legend-Liga 1', [2, 11], [29, 11]],
        ['trophy', 'Trophy Hunt', 'Legend-Liga 2', [16, 11], [22, 11]],
        ['spieleabend', 'Spieleabend', 'Discord · jeden Samstag 20 Uhr', null, null],
    ];
    export const anzahl = KALENDER.length;

    const p2 = (n: number) => String(n).padStart(2, '0');
    function stand(von: [number, number] | null, bis: [number, number] | null) {
        if (!von || !bis) return { text: 'Jeden Samstag', laeuft: false };
        const heute = new Date();
        heute.setHours(0, 0, 0, 0);
        const v = new Date(JAHR, von[1] - 1, von[0]);
        const b = new Date(JAHR, bis[1] - 1, bis[0]);
        if (v <= heute && heute <= b) return { text: 'Läuft', laeuft: true };
        const tage = Math.round((v.getTime() - heute.getTime()) / 864e5);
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
                <span class="mono zeit">{von && bis ? `${p2(von[0])}.${p2(von[1])}. – ${p2(bis[0])}.${p2(bis[1])}.` : 'Sa · 20:00'}</span>
                <span class="stand" class:laeuft={st.laeuft}>{st.text}</span>
            </div>
        {/each}
    </div>
</section>

<section class="band">
    <h2 class="d">Lost<span class="eis">SMP</span> 2026</h2>
    <div class="seite">
        <p>
            Unser eigener Survival-Server. Anmelden, einmal bezahlen, und du
            stehst automatisch auf der Whitelist.
        </p>
        <a class="knopf" href="/minecraft">Zum LostSMP <svg class="pf" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10M9 4l4 4-4 4" stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg></a>
    </div>
</section>
