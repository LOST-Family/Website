<script lang="ts">
    // Clanliste der Startseite: ein Reiter je Spiel, Zeilen wie auf der
    // statischen Seite. Die Daten kommen fertig aus Start.svelte.
    import { createEventDispatcher } from 'svelte';
    import ClanCard from './ClanCard.svelte';
    import type { GameType } from './auth';

    export let theme: 'dark' | 'light' = 'dark';
    export let spiele: {
        typ: GameType;
        name: string;
        einheit: string;
        kapazitaet: number;
        clans: any[];
        zahlen: Record<string, number | null>;
    }[] = [];
    export let laedt = true;
    export let fehler = false;

    const dispatch = createEventDispatcher();
    let aktiv: GameType = 'coc';
    $: spiel = spiele.find((s) => s.typ === aktiv) ?? spiele[0];

    function alle(e: MouseEvent) {
        if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
        e.preventDefault();
        dispatch('navigate', `${aktiv}/clans`);
    }
</script>

<section class="abschnitt" id="clans">
    <div class="abschnitt-kopf">
        <h2 class="d">Such dir deinen Clan</h2>
        <a class="textlink" href={'/' + aktiv + '/clans'} on:click={alle}>
            Alle {spiel?.einheit ?? 'Clans'}
            <svg class="pf" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10M9 4l4 4-4 4" stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round"/></svg>
        </a>
    </div>

    <div class="reiter" role="group" aria-label="Spiel wählen">
        {#each spiele as s}
            <button type="button" class:aktiv={s.typ === aktiv} aria-pressed={s.typ === aktiv} on:click={() => (aktiv = s.typ)}>
                {s.name}
            </button>
        {/each}
    </div>

    {#if laedt}
        <p class="leer unter">Clans werden geladen …</p>
    {:else if fehler || !spiel || spiel.clans.length === 0}
        <p class="leer unter">Die Clanliste ist gerade nicht erreichbar. Versuch es gleich noch einmal.</p>
    {:else}
        <div class="liste">
            {#each spiel.clans as clan, i (clan.tag)}
                <ClanCard
                    {clan}
                    {theme}
                    nr={i + 1}
                    gameType={spiel.typ}
                    kapazitaet={spiel.kapazitaet}
                    mitglieder={spiel.zahlen[clan.tag] ?? null}
                    on:navigate
                />
            {/each}
        </div>
    {/if}
</section>

<style>
    .reiter {
        padding: 0;
        margin-bottom: 8px;
        overflow-x: auto;
    }
    .leer {
        margin: 24px 0;
    }
</style>
