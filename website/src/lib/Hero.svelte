<script lang="ts">
    // Held der Startseite: randloses Bild, zweizeilige Überschrift, Leiste mit
    // Intro, Aktion und Kennzahlen. Zahlen kommen live aus Start.svelte.
    export let clanAnzahl: number | null = null;
    export let mitglieder: number | null = null;
    export let eventAnzahl: number = 5;
    export let theme: 'dark' | 'light' = 'dark';
    export let mounted: boolean = false;

    const woerter = ['', 'Ein', 'Zwei', 'Drei', 'Vier', 'Fünf', 'Sechs', 'Sieben', 'Acht', 'Neun', 'Zehn', 'Elf', 'Zwölf'];
    $: zeile1 =
        clanAnzahl && clanAnzahl > 1
            ? `${woerter[clanAnzahl] ?? clanAnzahl} Clans.`
            : 'Unsere Clans.';
</script>

<section class="held">
    <div class="bild"></div>
    <h1 class="d">
        <span>{zeile1}</span><br /><span class="zwei">Eine Familie.</span>
    </h1>
    <div class="leiste">
        <p class="intro">
            Clash of Clans, Clash Royale und Brawl Stars. Feste Clans für jedes
            Level, eine eigene Clankriegsliga und ein Discord, in dem man sich
            kennt.
        </p>
        <div class="aktion">
            <a class="knopf" href="#clans">Clan finden <svg class="pf" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10M9 4l4 4-4 4" stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg></a>
            <a class="knopf zweit" href="#discord">Discord</a>
        </div>
        <div class="daten">
            <div><b>{mitglieder ?? '–'}</b><span>Mitglieder</span></div>
            <div><b>3</b><span>Spiele</span></div>
            <div><b>{eventAnzahl}</b><span>Events im Monat</span></div>
        </div>
    </div>
</section>
