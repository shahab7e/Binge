<!-- A quiet page for those who want to give something back. Nothing in the app ever asks. -->
<script>
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { Bug, Check, Copy, Star } from "@lucide/svelte";
  import { COINS } from "./coins.js";
  import { setRoom, toneOf } from "./app.svelte.js";

  let copied = $state(null);
  let error = $state(null);
  let timer;
  onMount(() => setRoom(toneOf({ title: "Support" })));

  async function copy(coin) {
    try {
      await navigator.clipboard.writeText(coin.address);
      [copied, error] = [coin.name, null];
      clearTimeout(timer);
      timer = setTimeout(() => (copied = null), 2200);
    } catch {
      error = "The address could not be copied. Select it and press Ctrl C.";
    }
  }
  const go = (name) => invoke("open_link", { name }).catch((e) => (error = String(e)));
</script>

<div class="page">
  <h1>Support Binge</h1>
  <p class="lead">Binge is free, open source and made in spare time. No ads, no account, no tracking. If it made your evenings better, you can help keep it going.</p>

  <div class="free">
    <button class="btn main" onclick={() => go("source")}><Star size={19} />Star it on GitHub</button>
    <button class="btn" onclick={() => go("issues")}><Bug size={18} />Report a bug</button>
  </div>

  <h2>Buy the maker a coffee</h2>
  <ul>
    {#each COINS as coin (coin.name)}
      <li>
        <svg viewBox="-3 -3 {coin.size + 6} {coin.size + 6}" role="img" aria-label="QR code of the {coin.name} address"><rect x="-3" y="-3" width={coin.size + 6} height={coin.size + 6} fill="#fff" /><path d={coin.path} fill="#000" shape-rendering="crispEdges" /></svg>
        <h3>{coin.name}<span class="tag">{coin.net}</span></h3>
        <code dir="ltr">{coin.address}</code>
        <button class="btn" aria-label="Copy the {coin.name} address" onclick={() => copy(coin)}>{#if copied === coin.name}<Check size={17} />Copied{:else}<Copy size={17} />Copy{/if}</button>
      </li>
    {/each}
  </ul>
  <p class="note">Send each coin on its own network only. A transfer cannot be taken back.</p>
  {#if error}<p class="problem" role="alert">{error}</p>{/if}
</div>

<style>
  .page { max-width: 1120px; }
  .lead { max-width: 60ch; margin-top: 14px; color: var(--ink-2); font-size: 1.07em; }
  .free { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; margin: 24px 0 44px; }
  .free .btn { min-height: 50px; }
  ul { display: grid; grid-template-columns: repeat(auto-fit, minmax(250px, 1fr)); gap: 18px; margin: 18px 0; }
  li { display: grid; justify-items: start; gap: 12px; padding: 20px; border-radius: 18px; background: var(--band); }
  svg[role] { width: 100%; max-width: 190px; border-radius: 12px; justify-self: center; }
  h3 { display: flex; align-items: center; gap: 10px; margin-top: 4px; font-size: 1.07em; font-weight: 560; letter-spacing: 0; }
  code { font: 400 13px/1.5 ui-monospace, "Cascadia Mono", Consolas, monospace; color: var(--ink-2); overflow-wrap: anywhere; user-select: text; }
</style>
