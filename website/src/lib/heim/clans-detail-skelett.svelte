<script lang="ts">
    // Ladezustand einer Clan-Detailseite in ihrer echten Form: Wimpel links, Name, Tag, Text,
    // Kennzahlen; darunter die erste Reihe der Aufstellung. Erst nach 150 ms sichtbar (.skelett).
    // Auch für App.svelte gedacht (Warten auf die Anmeldung), damit dort nichts springt.
    import './clans-kader.css';
    export let titel = 'Clan wird geladen';
    export let zahlen = 4;
    export let mitReihe = false;
    /** false, wenn die Seite selbst schon den Rahmen (.hm-seite) stellt */
    export let rahmen = true;
</script>

<div class:kd-seite={rahmen} class:hm-seite={rahmen}>
    <div class="skelett" role="status" aria-busy="true">
        <span class="nur-vorleser">{titel} …</span>
        <div class="kd-sk-kopf" aria-hidden="true">
            <span class="sk kd-sk-wimpel"></span>
            <span class="kd-sk-text">
                <span class="sk kd-sk-name"></span>
                <span class="sk kd-sk-tag"></span>
                <span class="sk kd-sk-zeile"></span>
                <span class="sk kd-sk-zeile"></span>
                <span class="kd-sk-zahlen">{#each Array(zahlen) as _}<span class="sk"></span>{/each}</span>
            </span>
        </div>
        {#if mitReihe}
            <div class="kd-sk-reihe" aria-hidden="true">
                <div class="kd-reihe">
                    <span class="kd-rang"><span class="hm-gravur">Aufstellung</span></span>
                    <div class="kd-sk-zeilen">{#each Array(12) as _}<span class="sk"></span>{/each}</div>
                </div>
            </div>
        {/if}
    </div>
</div>
