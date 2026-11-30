<script lang="ts">
    import { onMount } from 'svelte';
    import DiscordCard from './DiscordCard.svelte';

    export let theme: 'dark' | 'light' = 'dark';
    export let fallbackIcon: string;

    let memberCount: number | null = null;
    const apiBaseUrl =
        import.meta.env.VITE_API_BASE_URL !== undefined
            ? import.meta.env.VITE_API_BASE_URL
            : '';

    onMount(async () => {
        try {
            const response = await fetch(`${apiBaseUrl}/api/guild`);
            if (response.ok) {
                const data = await response.json();
                memberCount = data.membercount;
            }
        } catch (e) {
            console.error('Failed to fetch guild info:', e);
        }
    });
</script>

<section class="abschnitt" id="discord">
    <div class="abschnitt-kopf">
        <h2 class="d">Komm in die <span class="eis">Community</span></h2>
        <p class="unter">Die Angriffsplanung läuft über Discord.</p>
    </div>
    <div class="server-liste">
        <DiscordCard guildId="733857906117574717" {fallbackIcon} {theme} totalMembers={memberCount} />
        <DiscordCard guildId="1108449987827876022" {theme} />
    </div>
</section>

<style>
    .server-liste {
        border-top: 1px solid var(--linie);
        max-width: 900px;
    }
    .abschnitt-kopf p {
        margin: 0;
    }
</style>
