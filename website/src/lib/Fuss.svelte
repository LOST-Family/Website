<script lang="ts">
    // Auf der Startseite („Vereinsheim“) nennt der Fuß alle vier Spiele als Satz statt als
    // Punkt-Untertitel und führt zum Discord; die übrigen Seiten bleiben wie website-neu/baue.py.
    export let heim = false;
</script>

<!-- Fuß wie website-neu/baue.py (Umzug 30.11.2026). Rechtsseiten sind statisch. -->
<footer class="fuss">
    <div class="wort d" aria-hidden="true">Lost Family</div>
    {#if heim}
        <div class="l">Clash of Clans, Clash Royale, Brawl Stars und Minecraft</div>
    {:else}
        <div class="l">Clash of Clans · Clash Royale · Brawl Stars</div>
    {/if}
    <div class="r">
        {#if heim}<a href="https://discord.com/invite/y9uypnc6">Discord</a>{/if}<a href="/impressum">Impressum</a><a href="/datenschutz">Datenschutz</a><a href="/agb">AGB</a><a href="/widerruf">Widerruf</a>
    </div>
</footer>
