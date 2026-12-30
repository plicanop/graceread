import { DEMO_DOCUMENT, DEMO_ENTRY_KEY, DEMO_EXAMPLE, reportTemporaryStorage } from "./demo/demoState";
import { cancelBrowserNarration, preloadBrowserSpeechVoices } from "./voice";

let webDemoActive = false;
let resetDemoStores: (() => void) | null = null;

export function isWebDemoMode(): boolean {
  return webDemoActive;
}

export const LATEST_RELEASE_FALLBACK_URL = "https://github.com/plicanop/graceread/releases/latest";

const LATEST_RELEASE_API_URL = "https://api.github.com/repos/plicanop/graceread/releases/latest";
let latestAppImageUrlPromise: Promise<string> | null = null;

async function fetchLatestAppImageUrl(): Promise<string> {
  if (typeof fetch !== "function") return LATEST_RELEASE_FALLBACK_URL;
  const controller = typeof AbortController === "function" ? new AbortController() : null;
  let timeoutId: ReturnType<typeof setTimeout> | undefined;
  const timeout = new Promise<string>((resolve) => {
    timeoutId = setTimeout(() => {
      try {
        controller?.abort();
      } catch {
        // Ignore abort failures from non-standard fetch implementations.
      }
      resolve(LATEST_RELEASE_FALLBACK_URL);
    }, 5000);
  });
  const request = (async () => {
    try {
      const response = await fetch(LATEST_RELEASE_API_URL, {
        headers: { Accept: "application/vnd.github+json" },
        signal: controller?.signal,
      });
      if (!response.ok) return LATEST_RELEASE_FALLBACK_URL;
      const payload: unknown = await response.json();
      const assets = payload && typeof payload === "object" && "assets" in payload &&
        Array.isArray((payload as { assets?: unknown }).assets)
        ? (payload as { assets: unknown[] }).assets
        : [];
      for (const asset of assets) {
        if (!asset || typeof asset !== "object") continue;
        const record = asset as Record<string, unknown>;
        if (typeof record.name === "string" && record.name.endsWith(".AppImage") &&
            typeof record.browser_download_url === "string" && record.browser_download_url) {
          return record.browser_download_url;
        }
      }
      return LATEST_RELEASE_FALLBACK_URL;
    } catch {
      return LATEST_RELEASE_FALLBACK_URL;
    }
  })();
  try {
    return await Promise.race([request, timeout]);
  } finally {
    if (timeoutId !== undefined) clearTimeout(timeoutId);
  }
}

export function resolveLatestAppImageUrl(): Promise<string> {
  if (!latestAppImageUrlPromise) {
    latestAppImageUrlPromise = fetchLatestAppImageUrl().catch(() => LATEST_RELEASE_FALLBACK_URL);
  }
  return latestAppImageUrlPromise;
}

export function resetWebDemoState(): void {
  if (!webDemoActive || typeof window === "undefined") return;
  try {
    cancelBrowserNarration();
  } catch {
    // Speech cancellation is best effort during reset.
  }
  try {
    resetDemoStores?.();
  } catch {
    // The reload below still restores a clean demo session.
  }
  try {
    window.location.reload();
  } catch {
    // Ignore hosts that disallow reload during teardown.
  }
}

export function installWebDemoIfBrowser() {
  if (typeof window === "undefined" || "__TAURI_INTERNALS__" in window) return;
  preloadBrowserSpeechVoices();

  type AnyRecord = Record<string, any>;
  type DemoDoc = {
    format: "pdf" | "epub" | "markdown" | "html";
    origin: string | null;
    revision: string | null;
    eligibility: any;
    id: string;
    title: string;
    pageCount: number;
    page: number;
    offset: number;
  };
  type LayoutWord = {
    text: string;
    rect: [number, number, number, number];
    size: number;
    bold: boolean;
    serif: boolean;
    color: string;
  };
  type Figure = { kind: string; x: number; y: number; w: number; h: number; data?: any };
  type Layout = { words: LayoutWord[]; figures: Figure[] };
  type Block =
    | {
        kind: "title" | "subtitle" | "heading" | "para" | "equation";
        text: string;
        full?: boolean;
        size?: number;
        bold?: boolean;
        serif?: boolean;
        color?: string;
        align?: "left" | "center" | "right";
      }
    | { kind: "figure"; figure: string; full?: boolean; height?: number; caption?: string }
    | {
        kind: "table";
        table: string;
        full?: boolean;
        caption?: string;
        headers: string[];
        rows: string[][];
        widths?: number[];
        highlight?: number;
      };
  type SavedState = {
    positions: Record<string, { page: number; offset: number }>;
    notes: Record<string, any[]>;
    noteSeq: number;
    editionStates: Record<string, any>;
    keptItems: any[];
    scene: any;
  };

  const w = window as unknown as AnyRecord;
  const PAGE_W = 900;
  const PAGE_H = 1224;
  const MARGIN_X = 54;
  const COL_GAP = 36;
  const COL_W = (PAGE_W - MARGIN_X * 2 - COL_GAP) / 2;
  const STORE_KEY = "graceread.webdemo.v2";
  const LEGACY_STORE_KEY = "graceread.webdemo.v1";

  const baseDocs: DemoDoc[] = [
    {
      id: DEMO_DOCUMENT,
      title: "Bitcoin: A Peer-to-Peer Electronic Cash System",
      format: "pdf",
      origin: "https://bitcoin.org/bitcoin.pdf",
      revision: "2009-01-03",
      eligibility: {
        triage: "full",
        chapters: [{ title: "1. Introduction", first_page: 1, page_count: 9 }],
        observations: [],
      },
      pageCount: 9,
      page: 1,
      offset: 0,
    },
    {
      id: "doc-harnesskg",
      title: "HarnessKG: Evolving Hypergraph Memory for LLM Context Engineering",
      format: "pdf",
      origin: "https://arxiv.org/abs/2612.19018",
      revision: "arXiv:2612.19018 · AAAI-27 extended version",
      eligibility: {
        triage: "full",
        chapters: [
          { title: "1 Introduction", first_page: 1, page_count: 2 },
          { title: "3 HarnessKG Architecture", first_page: 3, page_count: 3 },
          { title: "5 Experimental Setup", first_page: 6, page_count: 3 },
          { title: "7 Auditability & Conclusion", first_page: 10, page_count: 1 },
        ],
        observations: [],
      },
      pageCount: 10,
      page: 1,
      offset: 0,
    },
    {
      id: "doc-backprop",
      title: "Calculus on Computational Graphs: Backpropagation",
      format: "html",
      origin: "https://colah.github.io/posts/2015-08-Backprop/",
      revision: null,
      eligibility: {
        triage: "full",
        chapters: [{ title: "Calculus on Computational Graphs", first_page: 1, page_count: 1 }],
        observations: [],
      },
      pageCount: 1,
      page: 1,
      offset: 0,
    },
  ];
  const layouts = new Map<string, Layout>();
  const pageBuffers = new Map<string, ArrayBuffer>();
  const thumbnailCache = new Map<string, any>();
  const callbacks = new Map<number, (data: any) => any>();
  const listeners = new Map<string, Set<number>>();
  let nextCallback = 1;
  function getDoc(id: string): DemoDoc | undefined {
    return baseDocs.find((doc) => doc.id === id);
  }
  function sourceFor(doc: DemoDoc): AnyRecord {
    const pos = state.positions[doc.id];
    return { ...doc, page: pos?.page ?? doc.page, offset: pos?.offset ?? doc.offset };
  }
  function normalizeToken(value: string): string {
    return value.toLowerCase().replace(/[^a-z0-9]/g, "");
  }
  function tokenize(value: string): string[] {
    return value.split(/\s+/).map(normalizeToken).filter(Boolean);
  }
  function hash32(value: string): number {
    let hash = 2166136261;
    for (let i = 0; i < value.length; i++) {
      hash ^= value.charCodeAt(i);
      hash = Math.imul(hash, 16777619);
    }
    return (hash >>> 0) || 1;
  }
  function escapeXml(value: string): string {
    return value.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
  }

  function bitcoinPage(page: number): Block[] {
    const p = (text: string, full = false): Block => ({ kind: "para", text, full });
    const h = (text: string, full = false): Block => ({ kind: "heading", text, full });
    const fig = (figure: string, caption: string, full = false): Block => ({ kind: "figure", figure, caption, full });
    switch (page) {
      case 1:
        return [
          { kind: "title", text: "Bitcoin: A Peer-to-Peer Electronic Cash System", full: true },
          { kind: "subtitle", text: "Satoshi Nakamoto · 2008 · bitcoin.org/bitcoin.pdf", full: true },
          p("Abstract. A purely peer-to-peer version of electronic cash would allow online payments to be sent directly from one party to another without going through a financial institution. Digital signatures provide part of the solution, but the main benefits are lost if a trusted third party is still required to prevent double-spending. We propose a solution to the double-spending problem using a peer-to-peer network. The network timestamps transactions by hashing them into an ongoing chain of hash-based proof-of-work, forming a record that cannot be changed without redoing the proof-of-work. The longest chain serves as proof of the sequence of events and of the majority of CPU power behind it.", true),
          h("1. Introduction", true),
          p("Commerce on the Internet has come to rely almost exclusively on financial institutions serving as trusted third parties to process electronic payments. While the system works well enough for most transactions, it still suffers from the inherent weaknesses of the trust based model. Completely non-reversible transactions are not really possible, since financial institutions cannot avoid mediating disputes. Mediating disputes increases transaction costs, limiting the minimum practical transaction size and cutting off the possibility for small casual transactions, and there is a broader cost in the loss of ability to make non-reversible payments for non-reversible services."),
          fig("bitcoin-coin", "Figure 1. An electronic coin is transferred directly as a chain of digital signatures; no trusted third party is required."),
          p("With the possibility of reversal, the need for trust spreads. Merchants must be wary of their customers, hassling them for more information than they would otherwise need. A certain percentage of fraud is accepted as unavoidable. These costs and payment uncertainties can be avoided in person by using physical currency, but no mechanism exists to make payments over a communications channel without a trusted party. What is needed is an electronic payment system based on cryptographic proof instead of trust, allowing any two willing parties to transact directly with each other without the need for a trusted third party."),
          p("Transactions that are computationally impractical to reverse would protect sellers from fraud, and routine escrow mechanisms could easily be implemented to protect buyers. In this paper, we propose a solution to the double-spending problem using a peer-to-peer distributed timestamp server to generate computational proof of the chronological order of transactions. The system is secure as long as honest nodes collectively control more CPU power than any cooperating group of attacker nodes. The remainder of the paper develops the transaction model, timestamp server, proof-of-work, network rules, incentive structure, pruning method and simplified verification procedure."),
        ];
      case 2:
        return [
          h("2. Transactions"),
          p("We define an electronic coin as a chain of digital signatures. Each owner transfers the coin to the next by digitally signing a hash of the previous transaction and the public key of the next owner. A payee can verify the signatures to verify the chain of ownership. A transfer is therefore both an authorisation and a link to the history that produced the coin; anyone holding the public keys can check that every signature is valid and that the chain is unbroken."),
          fig("bitcoin-tx", "Figure 2. A transaction consumes signed inputs and creates new outputs, each bound to the previous owner's signature."),
          p("The problem of course is the payee can't verify that one of the owners did not double-spend the coin. A common solution is to introduce a trusted central authority, or mint, that checks every transaction for double spending. After each transaction, the coin must be returned to the mint to issue a new coin, and only coins issued directly from the mint are trusted not to be double-spent. The problem with this solution is that the fate of the entire money system depends on the company running the mint, with every transaction having to go through them just like a bank."),
          p("We need a way for the payee to know that the previous owners did not sign any earlier transactions. For our purposes, the earliest transaction is the one that counts, so we don't care about later attempts to double-spend. The only way to confirm the absence of a transaction is to be aware of all transactions. In the mint based model, the mint was aware of all transactions and decided which arrived first. To accomplish this without a trusted party, transactions must be publicly announced, and we need a system for participants to agree on a single history of the order in which they were received. The payee needs proof that at the time of each transaction, the majority of nodes agreed it was the first received."),
          p("The timestamp server provides exactly this public ordering. Instead of asking a mint to certify a coin, the network publishes a hash of a block of transactions and commits to the history by including the previous hash in each new block. A transaction is considered confirmed when it is buried under enough subsequent proof-of-work that reorganising the chain would require more computation than honest nodes can provide. This shifts the trust assumption from an institution to an open protocol whose participants can join and leave without permission."),
          p("Transactions also need to express value flexibly. A single input may come from a large previous transaction, while multiple inputs can combine smaller amounts. Outputs specify the value and the public key that may spend it, and any excess returns to the sender as change. Because every input is signed, a node can check that the sender owned the coins and that no input has already been spent in the same history. This simple input-output model is expressive enough for payments, escrow, multi-signature custody and other contracts built on top of the chain."),
        ];
      case 3:
        return [
          h("3. Timestamp Server"),
          p("A timestamp server works by taking a hash of a block of items to be timestamped and widely publishing the hash, such as in a newspaper or Usenet post. The timestamp proves that the data must have existed at that time, obviously, in order to get into the hash. Each timestamp includes the previous timestamp in its hash, forming a chain, with each additional timestamp reinforcing the ones before it. The publication need not reveal the contents of the block; it only binds the network to a value that cannot later be changed without invalidating the published hash."),
          fig("bitcoin-timestamp", "Figure 3. A timestamp server chains block hashes so that each new block reinforces every earlier timestamp."),
          p("In a peer-to-peer setting there is no newspaper of record and no trusted clock. The timestamp server is therefore distributed: every node receives candidate blocks, checks that their transactions are valid, and competes to extend the chain with a new hash. The chain itself becomes the public clock. A block's position is established by the accumulated work behind it rather than by a central authority's signature, and any participant can independently verify the entire history from the genesis block."),
          p("To make the history resistant to rewriting, the hash must be expensive to produce. A plain hash of a block can be recomputed instantly by anyone, so it proves existence only if the publisher is trusted not to backdate the record. The proof-of-work construction replaces that trust with a computational cost: finding a block hash below a target requires repeated trials, while checking a claimed hash requires a single evaluation. The next section describes how this cost is calibrated and why it makes the longest chain the natural canonical history."),
          p("The timestamp server also defines the order in which conflicting transactions are resolved. If two incompatible transactions are broadcast at nearly the same time, nodes may temporarily see different candidate blocks. They always extend the chain with the greatest accumulated proof-of-work, so the conflict is settled when one branch attracts more work. Miners and merchants can wait for additional confirmations to reduce the probability of a reversal; each new block makes an alternative history exponentially more expensive to produce."),
          p("Because the chain is public, it can be pruned and verified by participants with limited resources. A node does not need to trust a checkpoint or a central directory to know which history is canonical: it can download the headers, check the proof-of-work, and accept the chain with the most accumulated work. This design keeps entry costs low and lets the network tolerate nodes that disconnect, rejoin or behave adversarially without compromising the integrity of the committed history."),
        ];
      case 4:
        return [
          h("4. Proof-of-Work"),
          p("To implement a distributed timestamp server on a peer-to-peer basis, we will need to use a proof-of-work system similar to Adam Back's Hashcash, rather than newspaper or Usenet posts. The proof-of-work involves scanning for a value that when hashed, such as with SHA-256, the hash begins with a number of zero bits. The average work required is exponential in the number of zero bits required and can be verified by executing a single hash."),
          fig("bitcoin-pow", "Figure 4. A block header is hashed with an incrementing nonce until the digest falls below the network target."),
          p("Proof-of-work involves scanning for a value that when hashed, such as with SHA-256, the hash begins with a number of zero bits. For our timestamp network, we implement the proof-of-work by incrementing a nonce in the block until a value is found that gives the block's hash the required zero bits. Once the CPU effort has been expended to make it satisfy the proof-of-work, the block cannot be changed without redoing the work. As later blocks are chained after it, the work to change the block would include redoing all the blocks after it."),
          { kind: "equation", text: "H(block header || nonce) < target" },
          p("The longest chain not only serves as proof of the sequence of events witnessed, but proof that it came from the largest pool of CPU power. As long as a majority of CPU power is controlled by nodes that are not cooperating to attack the network, they'll generate the longest chain and outpace attackers. The proof-of-work difficulty is determined by a moving average targeting an average number of blocks per hour. If blocks are generated too fast, the difficulty increases; if blocks are slow to arrive, the target is relaxed so that the chain continues to grow at a predictable pace."),
          p("The target is encoded in the block header and is checked by every node independently. A miner who finds a valid nonce publishes the block, and other nodes verify both the hash and the transactions before extending it. Because the work is probabilistic, the time between blocks varies, but the expected work per block is stable. An attacker who wants to rewrite a confirmed transaction must produce a competing chain with more accumulated work than the honest chain, which becomes exponentially unlikely as confirmations accumulate."),
          p("Proof-of-work also provides a natural defence against Sybil attacks. Creating many identities is cheap, but each identity must still expend real computation to influence the canonical chain. The rule is therefore not one vote per node or one vote per coin, but one unit of work per block. This keeps the protocol open to new participants while making it costly for a coalition to censor transactions or reverse settled payments."),
        ];
      case 5:
        return [
          h("5. Network"),
          p("The network itself requires minimal structure. Messages are broadcast on a best effort basis, and nodes can leave and rejoin the network at will, accepting the longest proof-of-work chain as proof of what happened while they were gone. The steps to run the network are as follows: new transactions are broadcast to all nodes; each node collects new transactions into a block; each node works on finding a difficult proof-of-work for its block; when a node finds a proof-of-work, it broadcasts the block to all nodes; nodes accept the block only if all transactions in it are valid and not already spent; and nodes express their acceptance of the block by working on creating the next block in the chain, using the hash of the accepted block as the previous hash."),
          fig("bitcoin-network", "Figure 5. Nodes broadcast transactions and blocks on a best-effort network and extend the valid chain with the most work."),
          p("New transactions are broadcast to all nodes. Each node collects new transactions into a block. Each node works on finding a difficult proof-of-work for its block. When a node finds a proof-of-work, it broadcasts the block to all nodes. Nodes accept the block only if all transactions in it are valid and not already spent. Nodes express their acceptance of the block by working on creating the next block in the chain, using the hash of the accepted block as the previous hash."),
          p("Nodes always consider the longest chain to be the correct one and will keep working on extending it. If two nodes broadcast different versions of the next block simultaneously, some nodes may receive one or the other first. In that case, they work on the first one they received, but save the other branch in case it becomes longer. The tie will be broken when the next proof-of-work is found and one branch becomes longer; the nodes that were working on the other branch will then switch to the longer one."),
          p("New transaction broadcasts do not necessarily need to reach all nodes. As long as they reach many nodes, they will get into a block before long. Block broadcasts are also tolerant of dropped messages. If a node does not receive a block, it will request it when it receives the next block and realises it missed one. Nodes can leave and rejoin the network at will, accepting the longest proof-of-work chain as proof of what happened while they were gone."),
          p("The protocol is deliberately symmetric. There is no privileged server, no enrolment step and no requirement that every participant store the entire transaction history. A node that wants to participate in mining needs the current block headers and a pool of valid transactions; a merchant can verify payments with headers and Merkle branches; a full node can validate the entire chain. This redundancy is what makes the network resilient to failures, censorship and attempts to rewrite history."),
        ];
      case 6:
        return [
          h("6. Incentive"),
          p("By convention, the first transaction in a block is a special transaction that starts a new coin owned by the creator of the block. This adds an incentive for nodes to support the network, and provides a way to initially distribute coins into circulation, since there is no central authority to issue them. The steady addition of a constant amount of new coins is analogous to gold miners expending resources to add gold to circulation. In our case, it is CPU time and electricity that is expended."),
          fig("bitcoin-reward", "Figure 6. Block rewards and transaction fees compensate miners who extend the honest chain."),
          p("This adds an incentive for nodes to support the network, and provides a way to initially distribute coins into circulation. The incentive can also be funded with transaction fees. If the output value of a transaction is less than its input value, the difference is a transaction fee that is added to the incentive value of the block containing the transaction. Once a predetermined number of coins have entered circulation, the incentive can transition entirely to transaction fees and be completely inflation free."),
          { kind: "equation", text: "incentive = block_reward + sum(transaction_fees)" },
          p("The incentive may help encourage nodes to stay honest. If a greedy attacker is able to assemble more CPU power than all the honest nodes, he would have to choose between using it to defraud people by stealing back his payments, or using it to generate new coins. He ought to find it more profitable to play by the rules, such rules that favour him with more new coins than everyone else combined, than to undermine the system and the validity of his own wealth."),
          p("Transaction fees also solve the long-term funding problem. As block subsidies diminish, users who value confirmation can pay fees that prioritise their transactions in the next block. Miners include the highest-fee transactions first, so the fee market allocates scarce block space without a central scheduler. Fees are optional for low-value transfers and become meaningful when the network is congested, allowing the protocol to scale economically without changing its basic rules."),
          p("The combination of subsidies and fees aligns the interests of miners with the health of the ledger. A miner who withholds a valid block loses the opportunity to earn both reward and fees, and a miner who extends a competing branch must outspend the honest network. Rational participants therefore have a strong incentive to publish valid blocks promptly and to build on the chain that the rest of the network already accepts."),
        ];
      case 7:
        return [
          h("7. Reclaiming Disk Space"),
          p("Once the latest transaction in a coin is buried under enough blocks, the spent transactions before it can be discarded to save disk space. To facilitate this without breaking the block's hash, transactions are hashed in a Merkle tree, with only the root hash included in the block header. Old blocks can then be compacted by stubbing off branches of the tree. The interior hashes need not be stored at all; only the block header and the transactions that remain unspent are required to validate future payments."),
          fig("bitcoin-merkle", "Figure 7. A Merkle tree commits to every transaction in a block while allowing old branches to be pruned."),
          p("A block header contains a hash of the previous block, a timestamp, a target and a root hash of a Merkle tree of transactions. Old transactions can be pruned while the block header and root hash remain, preserving the integrity of the chain. A Merkle tree is a binary tree of hashes that commits to every transaction in the block. A block with a header of only 80 bytes can be verified by light clients without downloading the entire chain."),
          p("The block header is hashed repeatedly with a nonce to produce a proof-of-work. The root hash binds every transaction into the header without requiring the full transaction list to verify a single payment. To prove that a transaction is included in a block, a node supplies the transaction hash and the small set of sibling hashes along the path to the root. The verifier recomputes the root and compares it with the header; any change to a transaction changes the root and invalidates the proof."),
          p("Pruning is therefore safe for spent outputs but not for the header chain. Full nodes may keep only the headers and the unspent transaction outputs, discarding old transaction bodies once they are buried deeply enough. This reduces storage growth while preserving the ability to verify new blocks and answer light-client queries. Archival nodes can still retain the complete history, and the choice of how much to prune is local to each participant."),
          p("The 80-byte header is small enough that a client can store the entire proof-of-work chain on a phone or embedded device. Each header commits to its predecessor, so the header chain alone establishes the canonical history and the cumulative work behind it. Merkle branches then connect individual transactions to that history. This separation between the compact header chain and the larger transaction data is the foundation of simplified payment verification, which the next section describes."),
        ];
      case 8:
        return [
          h("8. Simplified Payment Verification"),
          p("It is possible to verify payments without running a full network node. A user only needs to keep a copy of the block headers of the longest proof-of-work chain, which he can get by querying network nodes until he's convinced he has the longest chain, and obtain the Merkle branch linking the transaction to the block it's timestamped in. He can't check the transaction for himself, but by linking it to a place in the chain he can see that a network node has accepted it, and blocks added after it further confirm the network has accepted it."),
          fig("bitcoin-spv", "Figure 8. A light client checks a payment by matching a Merkle branch against a block header in the longest chain."),
          p("As such, the verification is reliable as long as honest nodes control the network, but is more vulnerable if the network is overpowered by an attacker. While network nodes can verify transactions for themselves, the simplified method can be fooled by an attacker's fabricated transactions for as long as the attacker can continue to overpower the network. One strategy to protect against this would be to accept alerts from network nodes when they detect an invalid block, prompting the user's software to download the full block and alerted transactions to confirm the inconsistency."),
          h("9. Combining and Splitting Value"),
          p("Although it would be possible to handle coins individually, it would be unwieldy to make a separate transaction for every cent in a transfer. To allow value to be split and combined, transactions contain multiple inputs and outputs. Normally there will be either a single input from a larger previous transaction or multiple inputs combining smaller amounts, and at most two outputs: one for the payment, and one returning the change, if any, back to the sender."),
          p("A transaction that spends multiple inputs and creates two outputs is still a single atomic update. The chain of signatures proves ownership, while the Merkle branch proves inclusion in a block. Because inputs and outputs can fan out and fan in, the ledger forms a directed acyclic graph of value transfers. Wallets can select coins, create change and batch payments without changing the validation rules that every node applies."),
          p("There is never a need to extract the full standalone coin from a transaction. Splitting and combining value is handled transparently by the input-output structure, and a payment can be assembled from as many small coins as necessary. The only requirement is that the sum of inputs is at least the sum of outputs, with the difference becoming the transaction fee. This keeps the protocol simple while supporting arbitrary payment amounts and change handling."),
        ];
      default:
        return [
          h("10. Privacy"),
          p("The traditional banking model achieves a level of privacy by limiting access to information to the parties involved and the trusted third party. The necessity to announce all transactions publicly precludes this method, but privacy can still be maintained by breaking the flow of information in another place: by keeping public keys anonymous. The public can see that someone is sending an amount to someone else, but without information linking the transaction to anyone. This is similar to the level of information released by stock exchanges, where the time and size of individual trades, the tape, is made public, but without telling who the parties were."),
          p("As an additional firewall, a new key pair should be used for each transaction to keep them from being linked to a common owner. Some linking is still unavoidable with multi-input transactions, which necessarily reveal that their inputs were owned by the same owner. The risk is that if the owner of a key is revealed, linking could reveal other transactions that belonged to the same owner. Users can reduce this risk by avoiding address reuse, separating change addresses and routing payments through fresh keys."),
          h("11. Calculations"),
          p("We consider the scenario of an attacker trying to generate an alternate chain faster than the honest chain. Even if this is accomplished, it does not throw the system open to arbitrary changes, such as creating value out of thin air or taking money that never belonged to the attacker. Nodes are not going to accept an invalid transaction as payment, and honest nodes will never accept a block containing them. An attacker can only try to change one of his own transactions to take back money he recently spent."),
          { kind: "equation", text: "P(catch-up) ≈ (q/p)^z  when q < p" },
          fig("bitcoin-probability", "Figure 9. The probability that an attacker catches up decays exponentially as confirmations accumulate."),
          p("The race between the honest chain and an attacker chain can be characterized as a binomial random walk. The probability that the attacker can catch up drops exponentially as the number of blocks the attacker has to catch up with increases. With the odds against him, if he doesn't make a lucky lunge forward early on, his chances become vanishingly small as he falls further behind. New transactions are not broadcast to all nodes at once, so a merchant should wait for several confirmations before treating a payment as final."),
          h("12. Conclusion"),
          p("We have proposed a system for electronic transactions without relying on trust. We started with the usual framework of coins made from digital signatures, which provides strong control of ownership, but is incomplete without a way to prevent double-spending. To solve this, we proposed a peer-to-peer network using proof-of-work to record a public history of transactions that quickly becomes computationally impractical for an attacker to change. The network is robust in its unstructured simplicity, and participants can leave and rejoin at will."),
          p("References: S. Nakamoto, Bitcoin: A Peer-to-Peer Electronic Cash System, 2008. A. Back, Hashcash — A Denial of Service Counter-Measure, 2002. R. C. Merkle, A Digital Signature Based on a Conventional Encryption Function, 1987."),
        ];
    }
  }

  function harnessPage(page: number): Block[] {
    const p = (text: string, full = false): Block => ({ kind: "para", text, full });
    const h = (text: string, full = false): Block => ({ kind: "heading", text, full });
    const fig = (figure: string, caption: string, full = false, height?: number): Block => ({ kind: "figure", figure, caption, full, height });
    switch (page) {
      case 1:
        return [
          { kind: "title", text: "HarnessKG: Evolving Hypergraph Memory for LLM Context Engineering", full: true },
          { kind: "subtitle", text: "João Viterbo Vieira¹, José P. Carvalho¹,², A. Pedro Aguiar¹,²", full: true, bold: true, color: "#14151A" },
          { kind: "subtitle", text: "¹Faculty of Engineering, University of Porto, Portugal · ²SYSTEC-ARISE, University of Porto, Portugal", full: true },
          { kind: "subtitle", text: "arXiv:2612.19018 · Extended version accepted at AAAI-27 · 10-page structured sample PDF", full: true, size: 10.5 },
          p("Abstract. Large language models are increasingly deployed with frozen parametric weights, yet many high-stakes tasks depend on external knowledge that changes faster than retraining cycles. We study the inference harness—the surrounding retrieval, memory and orchestration layer—as a first-class object of optimisation. HarnessKG represents external memory as a searchable knowledge hypergraph whose hyperedges jointly encode entities, judgment rules and class-discriminative criteria. A deterministic compiler enforces structural guardrails, while an evolutionary search loop mutates and recombines hypergraph candidates using failures observed under a fixed evaluation budget. Across medical diagnosis (S2D), chemical retrosynthesis (USPTO) and legal reasoning (LawBench), evolving the harness raises average triad accuracy from 29.3% to 54.0% without updating model parameters. The resulting memory remains human-inspectable and can be transferred unchanged to a different frozen executor.", true),
          h("1. Introduction", true),
          p("Large language models are trained once and then frozen for deployment. Their parametric weights encode broad linguistic and world knowledge, but they cannot absorb a new hospital guideline, a revised chemical reaction rule or a freshly decided legal standard without expensive retraining. In practice, most of the adaptation that makes a model useful on a specialised task happens outside the weights, in the inference harness: the retrieval policy, memory representation, prompt structure, tool calls and validation loop that surround a frozen executor. Despite its importance, the harness is still hand-engineered and rarely optimised as a first-class object."),
          p("This paper introduces HarnessKG, a method for evolving a structured memory harness around a frozen language model. The central representation is a searchable knowledge hypergraph. Unlike a flat document store or a pairwise knowledge graph, a hyperedge can link several entities, a judgment rule and a class-discriminative criterion at the same time. A medical hyperedge might connect a symptom pattern, a disease class and an exclusion rule; a legal hyperedge might connect a fact pattern, a statutory element and a jurisdictional exception. Retrieval can therefore select memory that is relevant to the decision boundary, not merely similar to the query text."),
          p("HarnessKG optimises this memory through an evolutionary loop. A Builder proposes candidate hyperedges from failure traces, a deterministic compiler checks that labels and structure obey a fixed schema, and a frozen executor answers validation questions using the compiled memory. A validation scorer returns per-task feedback that drives mutation, recombination and staged pruning. The loop is budgeted: every candidate is evaluated under the same fixed evaluation budget, so improvements reflect the memory rather than extra inference or retries."),
          p("We evaluate HarnessKG on three technical domains with different decision structures: medical disease prediction on S2D, chemical retrosynthesis on USPTO and legal reasoning on LawBench. Starting from a no-memory executor, evolving the harness raises the triad average accuracy from 29.3% to 54.0% without retraining the underlying model. Gains are not uniform—similarity retrieval is strong on S2D but weak on LawBench—which motivates the hypergraph's explicit class-discriminative criteria. The compiled memory is also inspectable: a human can read each hyperedge, trace it to a failure or validation case and audit why it was promoted. Finally, we show that a memory evolved with one frozen executor transfers unchanged to DeepSeek-V4-Flash, raising average accuracy from 32.1% to 59.0%."),
        ];
      case 2:
        return [
          h("2. Problem Formulation"),
          p("We formalise the inference harness as a pair (M, π), where M is an external memory and π is a fixed interaction protocol around a frozen model fθ. The model parameters θ never change. Given an input query x, the protocol retrieves a subset of memory, renders it into a bounded context and asks fθ to produce a prediction ŷ. The learning problem is to choose M so that the expected task score is maximised under a fixed retrieval and evaluation budget."),
          p("We represent M as a searchable knowledge hypergraph M = (V, E, Φ). The set V contains typed entities such as findings, compounds, statutes, symptoms and values. Each hyperedge h ∈ E is a tuple h = (T_h, r_h, C_h, w_h), where T_h ⊆ V is a set of two or more entities, r_h is a natural-language judgment rule, C_h is a set of class-discriminative criteria that distinguish the target class from confusable alternatives, and w_h is a learned or evolved retrieval weight. A hyperedge is therefore not a fact about one pair of nodes; it is a reusable decision pattern over a configuration of entities."),
          { kind: "equation", text: "M = (V, E, Φ),   h = (T_h, r_h, C_h, w_h),   |T_h| ≥ 2" },
          p("Search over M is defined by a scoring function s(h, x) that combines lexical overlap, dense similarity, entity match and class-criterion match. Retrieval returns the top-k hyperedges under s, subject to diversity constraints that prevent near-duplicate rules from crowding the context. The executor then receives the query, the selected hyperedges and a fixed answer schema. The harness is successful when the retrieved hyperedges supply the missing discriminator that the frozen model cannot infer from its weights alone."),
          p("This formulation exposes two requirements that guide the rest of the design. First, hyperedges must be compositional: a single rule should be able to link several entities and multiple criteria without forcing an artificial pairwise decomposition. Second, the memory must remain auditable: every hyperedge should have a readable rule, a set of criteria and a provenance trail back to the failures that motivated it. Flat embedding stores satisfy neither requirement cleanly—they blur multi-entity relations into a vector and hide the decision criteria inside opaque similarity scores."),
          p("Finally, we treat the evaluation budget as part of the problem definition. A candidate memory is scored on a held-out validation split with a fixed number of executor calls, retrieval depth and decoding parameters. Without this constraint, an evolutionary search could appear to improve simply by retrieving more context or sampling more answers. Fixed-budget filtering ensures that every mutation is compared under the same inference cost, and it makes cross-domain and cross-model comparisons meaningful."),
          p("Class-discriminative criteria are the key difference from standard retrieval. On S2D, a query often contains enough surface similarity to retrieve the correct disease description, so a dense retriever can succeed. On LawBench, many cases share almost identical vocabulary while requiring different legal outcomes; the discriminating signal is a negative condition, an exception or a statutory element that similarity ranking suppresses. Hyperedges make those criteria explicit and retrievable, so the executor sees why one class applies and another does not."),
        ];
      case 3:
        return [
          h("3. HarnessKG Architecture", true),
          fig("harness-arch", "Figure 1. HarnessKG architecture. The Builder proposes memory edits; a deterministic compiler enforces schema and guardrails; the hypergraph memory is queried by a frozen executor and scored by a validation scorer whose feedback drives the next generation.", true, 246),
          p("HarnessKG separates memory construction into five components: Builder, Deterministic Compiler, Hypergraph Memory, Frozen Executor and Validation Scorer. The Builder is the only generative component. It receives a batch of validation failures, the current hypergraph and the task schema, and proposes structured edits: add a hyperedge, refine its judgment rule, add or remove a class-discriminative criterion, adjust a retrieval weight or merge two overlapping hyperedges. Proposals are expressed in a restricted JSON schema so that they can be checked mechanically before they ever reach the executor."),
          p("The Deterministic Compiler validates every proposal against the schema, the allowed entity types and the registered label set. It resolves references to existing entities, rejects unregistered classes, checks that each hyperedge has at least two entities and a non-empty rule, and writes the accepted edit into a new immutable memory version. Because compilation is deterministic, two runs with the same proposal and base memory produce the same compiled hypergraph, which makes rollback and audit straightforward."),
          p("Hypergraph Memory stores the compiled versions together with provenance. Each hyperedge records the failure case or validation example that motivated it, the Builder iteration that proposed it and the score change observed when it was tested. The memory is indexed by entity, rule text and criterion so that retrieval can combine lexical, dense and structural signals. When the executor receives a query, the retriever selects a small set of hyperedges whose entities and criteria match the input, and renders them as a compact structured context."),
          p("The Frozen Executor is the language model under evaluation. It never updates its weights and never sees the full memory. It receives only the query, the retrieved hyperedges and a fixed answer schema, and it returns a prediction with an optional short rationale. Because the executor is frozen, any improvement in accuracy can be attributed to the compiled memory and retrieval policy rather than to model drift or extra training. The same executor configuration is used for every candidate in an evolutionary run."),
          p("The Validation Scorer evaluates predictions on a held-out split and returns both an aggregate score and per-case diagnostics. Failures are clustered by entity and criterion so the Builder can see whether a mistake came from missing knowledge, an overly broad rule or a missing negative condition. The scorer also enforces the fixed evaluation budget: every candidate receives the same number of queries, retrieval depth and decoding steps. The resulting feedback signal closes the loop shown in Figure 1 and drives the next round of memory evolution."),
        ];
      case 4:
        return [
          h("3.2 Deterministic Compilation & Guardrails"),
          p("Evolutionary search over natural-language memory can easily drift. A Builder may invent labels that the executor has never seen, merge unrelated concepts into a single rule, or add criteria that are correlated with the validation set but not with the task. HarnessKG addresses this with a deterministic compiler that sits between the Builder and the hypergraph memory. The compiler is not a second language model; it is a set of schema checks, normalisation rules and structural invariants that every candidate must satisfy before evaluation."),
          p("The first guardrail is label registration. Each task declares a closed set of entity types and class labels. A proposed hyperedge may only reference labels in that set; unknown labels are rejected rather than silently mapped. This prevents the memory from accumulating private vocabulary that the frozen executor cannot interpret and keeps retrieval grounded in the task's actual ontology. When a new label is genuinely needed, it must be added to the schema by a human or by an explicit schema-evolution step, not smuggled in through a hyperedge."),
          p("The second guardrail is structural validity. Every hyperedge must contain at least two entities, exactly one judgment rule, at least one class-discriminative criterion and a bounded weight. Entity references are resolved against the current vocabulary; duplicate entities are collapsed; cycles in rule dependencies are rejected. The compiler also limits the maximum number of criteria per hyperedge and the maximum rule length so that retrieved context stays within the executor's token budget. These limits are enforced before scoring, which keeps the comparison between candidates fair."),
          p("The third guardrail is drift detection. Each compiled memory version is compared with its parent using structural metrics: number of hyperedges, entity coverage, rule-length distribution, criterion overlap and the fraction of rules that reference rare labels. If a candidate changes the structure beyond a configured threshold, the compiler flags it for review or rejects it. This prevents a single high-scoring mutation from collapsing the memory into a narrow set of rules that overfit the validation split."),
          p("The fourth guardrail is fixed evaluation budget filtering. A candidate is not promoted merely because it scores higher; it must score higher under the same budget as its parent and pass a stability check across multiple validation batches. The compiler records the exact budget used for each candidate and rejects any run that exceeds it. This is particularly important when the Builder proposes rules that encourage longer reasoning traces or more retrieval calls, because those changes can improve accuracy while increasing inference cost."),
          p("Finally, compilation is transactional. A candidate is compiled into a new immutable version, evaluated, and either promoted or discarded; the parent version is never modified in place. If evaluation fails or the process is interrupted, the previous version remains available and the memory can be rolled back without replaying the entire search. Together, these guardrails make evolution auditable and prevent the most common failure modes of self-modifying memory: unregistered labels, structural drift and budget inflation."),
        ];
      case 5:
        return [
          h("4. Evolutionary Memory Search", true),
          fig("harness-evolution", "Figure 2. Evolutionary memory search. Validation failures drive mutation, complementary high-performing candidates are recombined, and staged candidate pruning keeps only budget-valid improvements.", true, 246),
          p("HarnessKG treats memory evolution as a population-based search over compiled hypergraphs. A population contains several candidate memories that differ in their hyperedges, criteria and retrieval weights. Each generation begins by evaluating the population on the validation split with the frozen executor. The scorer returns per-case outcomes, and the Builder receives a compact failure trace: the query, the retrieved hyperedges, the executor's answer and the gold label. The trace is deliberately short so that the Builder focuses on the decision boundary rather than on reproducing the entire input."),
          p("Failure-driven mutation is the primary variation operator. For a failed case, the Builder proposes one of several edits: add a hyperedge that captures the missing distinction, sharpen an existing rule with a negative condition, add a class-discriminative criterion that separates the confusable class, or reduce the weight of a hyperedge that was retrieved but irrelevant. Each edit is compiled and scored in isolation before it is combined with other changes. This keeps credit assignment simple and prevents a single proposal from bundling many unrelated modifications."),
          p("Recombination combines complementary high-performing candidates. Two memories may solve different subsets of validation cases: one may be strong on rare classes, another on negative conditions or multi-entity configurations. The Builder receives both memories and the cases on which each succeeds, and proposes a merged hypergraph that keeps the union of non-conflicting hyperedges while resolving duplicate rules. The merged candidate is compiled and evaluated under the same budget as its parents; if it does not beat the better parent, it is discarded."),
          p("Staged candidate pruning controls cost. Newly proposed hyperedges first enter a small candidate pool and are tested on a focused subset of validation cases that are relevant to their entities and criteria. Only candidates that improve or preserve accuracy on that subset advance to the full validation split. This staged filter reduces executor calls dramatically because most proposals can be rejected cheaply, and it prevents weak mutations from crowding the population. The final population keeps a diversity constraint so that two near-identical memories cannot dominate."),
          p("The search terminates when the validation score stops improving for a fixed number of generations or when the evaluation budget is exhausted. The best compiled memory is then frozen and used for held-out test evaluation. Because every accepted edit has provenance, the final hypergraph can be inspected as a history of hypotheses: each rule records the failure that motivated it, the generation that proposed it and the score change it produced. This trace is valuable both for debugging and for human oversight."),
        ];
      case 6:
        return [
          h("5. Experimental Setup"),
          p("We evaluate HarnessKG under a frozen-executor protocol. For each domain, the executor is a fixed language model with no fine-tuning, no tool use beyond retrieval and a fixed decoding configuration. The same executor answers every baseline and every evolved memory. This design isolates the effect of the harness: if a method improves accuracy, the gain must come from what it stores, retrieves and presents to the model, not from additional training or a stronger base model."),
          p("The first benchmark is Medical S2D, a disease prediction task in which a case description is mapped to a disease class. The task tests the harness's ability to retrieve symptom patterns, exclusion rules and class-discriminative criteria. The second benchmark is Chemical USPTO retrosynthesis, where the model must predict a reaction precursor or transformation. This domain requires multi-entity hyperedges that link reactants, products, reagents and reaction conditions, and it punishes rules that memorise surface strings instead of chemical constraints."),
          p("The third benchmark is Legal LawBench, which covers legal reasoning tasks with fact patterns, statutory elements and exceptions. LawBench is deliberately difficult for similarity-based retrieval: many cases share vocabulary but require different outcomes because of a negative condition, a jurisdictional rule or a statutory element. We report accuracy on each benchmark and the triad average, the unweighted mean of the three domain scores. All methods use the same validation/test split and the same retrieval depth unless a baseline explicitly requires a different configuration."),
          p("We compare against six baselines. No-Memory gives the frozen executor only the query and answer schema. BM25 retrieves passages with sparse lexical matching. Dense RAG uses a bi-encoder retriever over the same document corpus. ACE adds an adaptive context engineering loop that rewrites retrieved context. MCE uses a memory construction and editing procedure with structured notes. Meta-Harness optimises a harness configuration over prompts, retrieval settings and tool policies. Each baseline is tuned on the validation split under the same budget, and the best validation configuration is evaluated once on the test split."),
          p("The frozen executor protocol also fixes the evaluation budget. Each query receives a fixed maximum number of retrieved hyperedges or passages, a fixed context length and a fixed number of decoding steps. The Builder and any adaptive baseline may use the validation split for search, but they cannot spend additional executor calls at test time. This prevents methods from gaining an advantage by retrieving more context or sampling multiple answers. We report average accuracy across three seeds and include the standard deviation in the appendix."),
          p("Finally, we record the cost of building memory separately from the cost of using it. Builder calls, compiler checks, validation queries and wall-clock time are logged for every run. This distinction matters in practice: a method that is expensive to build but cheap to query may be attractive for a stable domain, while a method that requires frequent rebuilding may not be. The next section reports the main benchmark results and then analyses where the gains come from."),
        ];
      case 7:
        return [
          h("5.2 Main Benchmark Results", true),
          {
            kind: "table",
            table: "table-1",
            full: true,
            caption: "Table 1. Main benchmark results on frozen executors across medical, chemical and legal reasoning. Higher is better; HarnessKG reaches 54.0% average without retraining.",
            headers: ["Method", "Medical (S2D)", "Chemical (USPTO)", "Legal (LawBench)", "Average"],
            rows: [
              ["No Memory", "66.5", "12.0", "9.3", "29.3%"],
              ["ACE", "76.4", "12.0", "39.3", "42.6%"],
              ["MCE", "81.0", "23.7", "49.7", "51.4%"],
              ["Meta-Harness", "88.2", "18.0", "49.0", "51.7%"],
              ["HarnessKG", "87.4", "21.3", "53.3", "54.0%"],
            ],
            widths: [0.34, 0.17, 0.17, 0.17, 0.15],
            highlight: 4,
          },
          p("Table 1 reports the main results under the frozen executor protocol. No-Memory achieves 66.5% on Medical S2D, 12.0% on Chemical USPTO and 9.3% on Legal LawBench, for an average of 29.3%. The pattern is informative: the frozen model already has substantial medical knowledge, but it struggles badly when the task requires a precise multi-entity transformation or a legal exception. A harness that only adds generic context cannot close those gaps."),
          p("ACE improves the average to 42.6% (76.4 / 12.0 / 39.3), mainly through better prompt and context construction on S2D and LawBench, but it does not move chemical retrosynthesis. MCE reaches 51.4% (81.0 / 23.7 / 49.7) by building structured memory notes, showing that explicit memory helps across all three domains. Meta-Harness reaches 51.7% (88.2 / 18.0 / 49.0) by optimising harness configuration, with the strongest medical score but weaker chemical performance."),
          p("HarnessKG achieves 87.4% on Medical S2D, 21.3% on Chemical USPTO and 53.3% on Legal LawBench, for an average of 54.0%. It is the best method on LawBench and the best average overall. On S2D it is slightly below Meta-Harness (87.4 vs 88.2), which is expected because similarity retrieval already works well on that task and the hypergraph's additional structure is less necessary. The important result is that a single memory representation improves all three domains without retraining the executor."),
          p("The chemical results deserve comment. All methods remain far below medical accuracy because USPTO requires precise multi-entity transformations and the frozen executor often retrieves plausible but chemically invalid precursors. HarnessKG's 21.3% is the best chemical score among the evolutionary methods, and its hyperedges make reactant, reagent and condition constraints explicit. The remaining gap is a limitation of the frozen executor's chemistry knowledge and of the small validation set, not of the memory format alone."),
          p("The average gain from No-Memory to HarnessKG is 24.7 percentage points, and the gain over the strongest baseline, Meta-Harness, is 2.3 points. The per-domain pattern shows why a single aggregate can hide important differences: Meta-Harness wins on S2D, HarnessKG wins on LawBench, and MCE is competitive on Chemistry. We therefore report all three domains throughout the paper and treat the triad average as a summary rather than a substitute for domain-level analysis."),
        ];
      case 8:
        return [
          h("6. Ablations & Score-Guided Retrieval"),
          p("We ablate the hypergraph representation to understand which components produce the gains. Removing class-discriminative criteria and keeping only entities and judgment rules reduces LawBench accuracy substantially, while S2D changes little. This confirms that explicit criteria matter most when the input vocabulary is shared across classes and the decision depends on an exception or a negative condition. Removing multi-entity hyperedges hurts Chemistry most, because retrosynthesis requires linking reactants, reagents and products rather than matching a single entity."),
          p("We also compare retrieval strategies. A pure similarity retriever matches on S2D but fails on LawBench: in our ablation, similarity retrieval reaches 55.0% on S2D but only 22.0% on LawBench, because lexically similar legal cases often have opposite outcomes. Score-guided retrieval combines similarity with class-criterion match and provenance weight, and raises LawBench to 53.3%. The gap between 55.0 and 22.0 is the clearest evidence that retrieval must be aware of the decision boundary, not only of surface overlap."),
          p("Score-guided retrieval works in two stages. First, candidate hyperedges are retrieved by a mixture of lexical, dense and entity scores. Second, each candidate is reranked by a learned scorer that predicts whether its criteria discriminate the target class from the nearest confusable class. The reranker is trained from validation outcomes and never sees the test split. Because the scorer operates on compiled hyperedges, its decisions can be inspected: a reviewer can see which criterion contributed to a retrieval decision and why a competing hyperedge was suppressed."),
          p("Builder cost and runtime are modest relative to the executor calls they save. On average, one evolutionary generation requires a small batch of Builder proposals, a deterministic compilation pass and a focused validation run. Staged pruning rejects most candidates on a small subset of cases, so the full validation split is reserved for promising mutations. The compiled memory is queried with a fixed retrieval depth, and the executor's context length does not grow with the number of generations. Runtime is therefore dominated by validation queries, not by memory size."),
          p("We also measure sensitivity to the number of hyperedges. Accuracy rises quickly as the memory grows from empty to a few dozen hyperedges, then plateaus; adding many low-weight hyperedges increases retrieval noise without improving validation score. The compiler's weight bound and diversity constraint keep the memory compact. In our runs, the final HarnessKG memory is small enough to inspect manually, which is an important practical advantage over methods that rely on large opaque indexes."),
          p("Finally, we test a no-evolution control that compiles a hand-written memory with the same schema and retrieval pipeline. The hand-written memory improves over No-Memory but trails HarnessKG on every domain, especially LawBench, where discovering the right exceptions and negative conditions is tedious for a human author. This suggests that the evolutionary loop is doing real search rather than merely reformatting existing knowledge, while the deterministic compiler keeps the result readable and reviewable."),
        ];
      case 9:
        return [
          h("6.5 Cross-Model Transfer to DeepSeek-V4-Flash", true),
          {
            kind: "table",
            table: "table-2",
            full: true,
            caption: "Table 2. Transfer of a frozen HarnessKG hypergraph to DeepSeek-V4-Flash. The memory is used unchanged; only the frozen executor changes.",
            headers: ["Domain", "Baseline", "+ HarnessKG", "Gain"],
            rows: [
              ["Medical (S2D)", "71.2%", "86.5%", "+15.3 pp"],
              ["Chemistry (USPTO)", "12.0%", "26.0%", "+14.0 pp"],
              ["Legal (LawBench)", "13.0%", "64.7%", "+51.7 pp"],
              ["Average", "32.1%", "59.0%", "+27.0 pp"],
            ],
            widths: [0.34, 0.22, 0.24, 0.20],
            highlight: 3,
          },
          p("A practical harness should not be tied to a single model. We therefore freeze the HarnessKG hypergraph evolved with the original executor and transfer it unchanged to DeepSeek-V4-Flash. No Builder calls, compilation edits or retuning are performed with the new model. The same retrieval depth, context format and answer schema are used, so any change in accuracy reflects how well the existing memory matches the new frozen executor."),
          p("Table 2 reports the transfer results. On Medical S2D, accuracy rises from 71.2% to 86.5%. On Chemical USPTO, it rises from 12.0% to 26.0%. On Legal LawBench, it rises from 13.0% to 64.7%. The average moves from 32.1% to 59.0%, a gain of 27.0 percentage points. The transfer is strongest on LawBench, where the compiled class-discriminative criteria supply the missing decision boundary even though the new model's parametric legal knowledge is different from the original executor's."),
          p("The chemical result is also encouraging: a memory evolved on one model more than doubles the new model's accuracy. This suggests that the hyperedges encode domain constraints that are not specific to a particular network. Medical accuracy improves by 15.3 points, and the transferred memory retains its structured format without any adaptation. We did not observe a domain where transfer degraded accuracy, although the magnitude of the gain varies with how much of the domain knowledge was already parametric in the new model."),
          p("Transfer also preserves auditability. The same hyperedges, criteria and provenance records are visible to a reviewer after transfer, so a domain expert can check whether a rule that helped the original executor is still appropriate for the new one. In practice, we recommend a small validation review before deploying a transferred memory in a regulated setting, even when the aggregate gain is large. The review can focus on hyperedges whose criteria reference domain assumptions that may differ between models or institutions."),
          p("We note two caveats. First, DeepSeek-V4-Flash was not used to evolve the memory, so the comparison measures transfer rather than joint optimisation; a memory evolved directly with the new executor might score higher. Second, the transferred memory was selected using the original validation split, and the new model's validation split is not identical. We report the transfer results as evidence that compiled hypergraphs are portable, not as a claim that a single memory is universally optimal for every frozen executor."),
        ];
      default:
        return [
          h("7. Auditability, Limitations & Conclusion"),
          p("HarnessKG keeps memory human-inspectable. Every hyperedge contains a small set of entities, a readable judgment rule, explicit class-discriminative criteria and a provenance trail. A domain expert can ask why a rule exists, which validation case motivated it, which generation proposed it and how the score changed when it was promoted. This is a different kind of transparency from inspecting model weights: the memory is a compact set of hypotheses that can be edited, rejected or audited directly. In high-stakes domains such as medicine, chemistry and law, this inspectability is often as important as raw accuracy."),
          p("The approach has limitations. The hypergraph schema must be defined for each domain, and the compiler can only enforce the invariants it knows about. If the entity types or class labels are wrong, evolution will optimise within the wrong ontology. The Builder is still a language model and can propose plausible but unsupported rules; deterministic compilation catches structural errors but cannot verify every semantic claim. Validation splits may contain leakage or spurious correlations, and a memory that scores well on validation can still fail under distribution shift."),
          p("Our benchmark coverage is also limited. S2D, USPTO and LawBench are structured tasks with relatively small validation sets, and the frozen executor protocol fixes a particular retrieval depth and context length. Results may differ with longer contexts, tool use or multi-turn interaction. We report three seeds and per-domain scores, but we do not claim that HarnessKG solves open-ended research or clinical decision-making. The transferred-memory experiment shows portability between two executors, not universality across all models."),
          p("There are also cost and operational considerations. Evolving a memory requires validation queries, Builder calls and compiler runs, and the memory must be re-evaluated when the executor, ontology or task distribution changes. Staged pruning and fixed-budget filtering keep these costs bounded, but they do not eliminate them. In deployment, a human review step should accompany promotion of new hyperedges, especially when a rule changes a class boundary or introduces a negative condition that could exclude valid cases."),
          p("Despite these caveats, the results support a simple conclusion: for frozen language models, the inference harness is a powerful and inspectable place to invest. Representing external memory as a searchable knowledge hypergraph lets a system encode multi-entity relations, judgment rules and class-discriminative criteria in one structure. A deterministic compiler keeps evolution honest, and an evolutionary search loop can improve average triad accuracy from 29.3% to 54.0% without retraining. The compiled memory transfers unchanged to a different frozen executor and remains readable by humans, which makes it a practical foundation for trustworthy context engineering."),
          p("References: J. V. Vieira, J. P. Carvalho and A. P. Aguiar, HarnessKG: Evolving Hypergraph Memory for LLM Context Engineering, arXiv:2612.19018, 2026. Additional references include ACE, MCE, Meta-Harness, S2D, USPTO and LawBench benchmark papers, and work on knowledge hypergraphs and retrieval-augmented generation."),
        ];
    }
  }

  function backpropPage(): Block[] {
    return [
      { kind: "title", text: "Calculus on Computational Graphs: Backpropagation", full: true },
      { kind: "subtitle", text: "Christopher Olah · colah's blog · 2015", full: true },
      { kind: "heading", text: "Introduction" },
      { kind: "para", text: "Backpropagation is a common method for training artificial neural networks. It is a way of computing the gradient of a function with respect to its inputs by walking the computational graph backwards and applying the chain rule at each node." },
      { kind: "figure", figure: "backprop", caption: "Figure 1. Forward values flow from inputs to loss while backward gradients flow in the opposite direction." },
      { kind: "para", text: "A computational graph represents a mathematical expression as a graph of operations. Each node computes a value from its inputs and forwards it to its consumers. To compute derivatives efficiently we cache the forward values and propagate gradients from the output back to every input." },
      { kind: "heading", text: "The Chain Rule" },
      { kind: "para", text: "The chain rule tells us how to differentiate composite functions. If y = f(g(x)), then dy/dx = f'(g(x)) * g'(x). In a computational graph, each edge carries a local derivative, and the total derivative is the sum over all paths from input to output." },
      { kind: "equation", text: "dL/dx = sum over paths of product of local derivatives" },
      { kind: "para", text: "Backpropagation is not a different kind of differentiation. It is an efficient algorithm for evaluating the chain rule on a graph, reusing intermediate derivatives so that the cost of computing all gradients is comparable to a constant number of forward passes." },
      { kind: "para", text: "The same idea powers reverse-mode automatic differentiation in modern machine learning frameworks. Forward-mode differentiation propagates tangents from inputs to outputs, while reverse-mode differentiation propagates adjoints from outputs to inputs and is especially efficient when the output is a scalar loss." },
      { kind: "para", text: "Understanding the graph view makes it clear why residual connections and well-conditioned operations help optimization: gradients flow along edges, and each local derivative scales the signal that passes backward through the network." },
      { kind: "heading", text: "Further Reading" },
      { kind: "para", text: "The chain rule, computational graphs and reverse-mode automatic differentiation are foundational tools for reasoning about neural networks, optimization and scientific computing." },
    ];
  }
  function contentFor(id: string, page: number): Block[] {
    if (id === DEMO_DOCUMENT) return bitcoinPage(page);
    if (id === "doc-harnesskg") return harnessPage(page);
    if (id === "doc-backprop") return backpropPage();
    throw new Error("This sample is unavailable.");
  }

  const CONTENT_TOP = 74;
  const CONTENT_BOTTOM = PAGE_H - 66;
  const CONTENT_W = PAGE_W - MARGIN_X * 2;
  const BODY_BASE = 17;
  const TITLE_SIZE = 30;
  const HEADING_SIZE = 20;
  const CAPTION_SIZE = 11.5;

  let measureCtx: CanvasRenderingContext2D | null = null;
  function fontFor(size: number, bold: boolean, serif: boolean): string {
    return `${bold ? "600" : "400"} ${size}px ${serif ? 'Georgia, "Times New Roman", serif' : '"Helvetica Neue", Arial, sans-serif'}`;
  }
  function textWidth(text: string, size: number, bold: boolean, serif: boolean): number {
    if (typeof document !== "undefined") {
      if (!measureCtx) measureCtx = document.createElement("canvas").getContext("2d");
      if (measureCtx) {
        measureCtx.font = fontFor(size, bold, serif);
        return measureCtx.measureText(text).width;
      }
    }
    return text.length * size * (serif ? 0.5 : 0.54);
  }
  function spaceWidth(size: number, bold: boolean, serif: boolean): number {
    return textWidth(" ", size, bold, serif) || size * 0.28;
  }
  type LineWord = { text: string; width: number };
  type BrokenLine = { words: LineWord[]; width: number };
  function breakLines(text: string, maxW: number, size: number, bold: boolean, serif: boolean): BrokenLine[] {
    const tokens = text.split(/\s+/).filter(Boolean);
    if (!tokens.length) return [];
    const space = spaceWidth(size, bold, serif);
    const lines: BrokenLine[] = [];
    let words: LineWord[] = [];
    let width = 0;
    const flush = () => {
      if (!words.length) return;
      lines.push({ words, width });
      words = [];
      width = 0;
    };
    for (const token of tokens) {
      const w = textWidth(token, size, bold, serif);
      const extra = words.length ? space + w : w;
      if (words.length && width + extra > maxW) flush();
      const actual = words.length ? space + w : w;
      words.push({ text: token, width: w });
      width += actual;
    }
    flush();
    return lines;
  }
  function pushBrokenLine(
    words: LayoutWord[],
    line: BrokenLine,
    x: number,
    y: number,
    maxW: number,
    size: number,
    bold: boolean,
    serif: boolean,
    color: string,
    align: "left" | "center" | "right",
    space: number,
  ) {
    let startX = x;
    if (align === "center") startX = x + Math.max(0, (maxW - line.width) / 2);
    else if (align === "right") startX = x + Math.max(0, maxW - line.width);
    let cursor = startX;
    for (const token of line.words) {
      words.push({
        text: token.text,
        rect: [cursor / PAGE_W, y / PAGE_H, token.width / PAGE_W, (size * 1.18) / PAGE_H],
        size,
        bold,
        serif,
        color,
      });
      cursor += token.width + space;
    }
  }
  function addTextLines(
    words: LayoutWord[],
    text: string,
    x: number,
    y: number,
    maxW: number,
    size: number,
    lineH: number,
    bold: boolean,
    serif: boolean,
    color: string,
    align: "left" | "center" | "right",
  ): number {
    const lines = breakLines(text, maxW, size, bold, serif);
    const space = spaceWidth(size, bold, serif);
    let cy = y;
    for (const line of lines) {
      pushBrokenLine(words, line, x, cy, maxW, size, bold, serif, color, align, space);
      cy += lineH;
    }
    return cy;
  }

  type TableRowLayout = {
    cells: { lines: BrokenLine[]; align: "left" | "center" }[];
    height: number;
  };
  type TableMetrics = {
    colWidths: number[];
    header: TableRowLayout;
    rows: TableRowLayout[];
    totalHeight: number;
  };
  function measureTable(block: Extract<Block, { kind: "table" }>, width: number): TableMetrics {
    const size = 12;
    const lineH = 17;
    const padX = 8;
    const padY = 7;
    const fractions = block.widths && block.widths.length === block.headers.length
      ? block.widths
      : block.headers.map(() => 1 / block.headers.length);
    const sum = fractions.reduce((a, b) => a + b, 0) || 1;
    const colWidths = fractions.map((f) => (width * f) / sum);
    const layoutRow = (cells: string[], bold: boolean): TableRowLayout => {
      const laid = cells.map((text, col) => {
        const inner = Math.max(20, colWidths[col] - padX * 2);
        return {
          lines: breakLines(text, inner, size, bold, false),
          align: (col === 0 ? "left" : "center") as "left" | "center",
        };
      });
      const maxLines = Math.max(1, ...laid.map((cell) => cell.lines.length));
      return { cells: laid, height: maxLines * lineH + padY * 2 };
    };
    const header = layoutRow(block.headers, true);
    const rows = block.rows.map((row, index) => layoutRow(row, block.highlight === index));
    return {
      colWidths,
      header,
      rows,
      totalHeight: header.height + rows.reduce((sumRows, row) => sumRows + row.height, 0),
    };
  }
  function pushTable(
    words: LayoutWord[],
    figures: Figure[],
    block: Extract<Block, { kind: "table" }>,
    x: number,
    y: number,
    width: number,
    commit: boolean,
  ): number {
    const metrics = measureTable(block, width);
    const size = 12;
    const lineH = 17;
    const padX = 8;
    const space = spaceWidth(size, false, false);
    const colX: number[] = [x];
    for (const w of metrics.colWidths) colX.push(colX[colX.length - 1] + w);
    const rowY: number[] = [y, y + metrics.header.height];
    for (const row of metrics.rows) rowY.push(rowY[rowY.length - 1] + row.height);
    if (commit) {
      figures.push({
        kind: "table",
        x,
        y,
        w: width,
        h: metrics.totalHeight,
        data: { cols: colX, rows: rowY, highlight: block.highlight },
      });
      const pushRow = (row: TableRowLayout, top: number, bold: boolean) => {
        row.cells.forEach((cell, col) => {
          const cellX = colX[col] + padX;
          const inner = colX[col + 1] - colX[col] - padX * 2;
          const textH = Math.max(1, cell.lines.length) * lineH;
          const startY = top + (row.height - textH) / 2;
          cell.lines.forEach((line, lineIndex) => {
            pushBrokenLine(words, line, cellX, startY + lineIndex * lineH, inner, size, bold, false, "#14151A", cell.align, space);
          });
        });
      };
      pushRow(metrics.header, y, true);
      metrics.rows.forEach((row, index) => pushRow(row, rowY[index + 1], block.highlight === index));
    }
    return y + metrics.totalHeight;
  }

  type FlowMetrics = {
    bodySize: number;
    bodyLine: number;
    headingSize: number;
    headingLine: number;
    eqSize: number;
    eqLine: number;
    captionSize: number;
    captionLine: number;
    paraGap: number;
  };
  function flowMetrics(bodySize: number, factor: number): FlowMetrics {
    const f = Math.max(1.5, Math.min(1.8, factor));
    return {
      bodySize,
      bodyLine: bodySize * f,
      headingSize: HEADING_SIZE,
      headingLine: HEADING_SIZE * (1.38 + (f - 1.5) * 0.5),
      eqSize: 17,
      eqLine: 17 * (1.48 + (f - 1.5) * 0.55),
      captionSize: CAPTION_SIZE,
      captionLine: CAPTION_SIZE * (1.4 + (f - 1.5) * 0.4),
      paraGap: Math.max(14, Math.min(18, 16 + (f - 1.5) * 4)),
    };
  }
  function blockHeight(block: Block, width: number, m: FlowMetrics): number {
    if (block.kind === "heading") {
      return Math.max(1, breakLines(block.text, width, m.headingSize, true, false).length) * m.headingLine + 8;
    }
    if (block.kind === "para") {
      return Math.max(1, breakLines(block.text, width, m.bodySize, false, true).length) * m.bodyLine + m.paraGap;
    }
    if (block.kind === "equation") {
      return Math.max(1, breakLines(block.text, width, m.eqSize, false, true).length) * m.eqLine + m.paraGap;
    }
    if (block.kind === "figure") {
      const figH = block.height ?? 190;
      const capLines = block.caption ? breakLines(block.caption, width, m.captionSize, false, false).length : 0;
      return figH + (capLines ? 5 + capLines * m.captionLine : 0) + m.paraGap;
    }
    if (block.kind === "table") {
      const capLines = block.caption ? breakLines(block.caption, width, m.captionSize, false, false).length : 0;
      const tableH = measureTable(block, width).totalHeight;
      return (capLines ? capLines * m.captionLine + 6 : 0) + tableH + m.paraGap;
    }
    const size = block.kind === "title" ? TITLE_SIZE : block.kind === "subtitle" ? 12 : block.kind === "heading" ? HEADING_SIZE : block.kind === "equation" ? 17 : 15.5;
    const lineH = block.kind === "title" ? size * 1.38 : block.kind === "subtitle" ? size * 1.42 : block.kind === "heading" ? size * 1.4 : block.kind === "equation" ? size * 1.48 : size * 1.55;
    return Math.max(1, breakLines(block.text, width, size, block.bold ?? false, block.serif ?? false).length) * lineH + 8;
  }
  function flowTotal(blocks: Block[], width: number, m: FlowMetrics): number {
    return blocks.reduce((sum, block) => sum + blockHeight(block, width, m), 0);
  }
  type FlowResult = { bottom: number; overflow: boolean; col0: number; col1: number };
  function runFlow(
    blocks: Block[],
    m: FlowMetrics,
    contentTop: number,
    maxY: number,
    colLimit: number,
    words: LayoutWord[] | null,
    figures: Figure[] | null,
  ): FlowResult {
    const colX = (index: number) => MARGIN_X + index * (COL_W + COL_GAP);
    let col = 0;
    let y = contentTop;
    let col0Bottom = contentTop;
    let col1Bottom = contentTop;
    let overflow = false;
    const limit = () => (col === 0 ? Math.min(maxY, contentTop + colLimit) : maxY);
    const finishCol = () => {
      if (col === 0) col0Bottom = Math.max(col0Bottom, y);
      else col1Bottom = Math.max(col1Bottom, y);
    };
    const ensure = (height: number): boolean => {
      if (y + height <= limit()) return true;
      if (col === 0) {
        col = 1;
        y = contentTop;
        return y + height <= limit();
      }
      overflow = true;
      return false;
    };
    for (let index = 0; index < blocks.length; index++) {
      const block = blocks[index];
      if (block.kind === "heading") {
        const lines = breakLines(block.text, COL_W, m.headingSize, true, false);
        const height = Math.max(1, lines.length) * m.headingLine;
        let keep = height;
        const next = blocks[index + 1];
        if (next && next.kind === "para") keep += Math.min(2 * m.bodyLine, Math.max(0, blockHeight(next, COL_W, m) - m.paraGap));
        ensure(keep);
        const space = spaceWidth(m.headingSize, true, false);
        let cy = y;
        for (const line of lines) {
          if (words) pushBrokenLine(words, line, colX(col), cy, COL_W, m.headingSize, true, false, "#14151A", "left", space);
          cy += m.headingLine;
        }
        y = cy + 8;
      } else if (block.kind === "para") {
        const lines = breakLines(block.text, COL_W, m.bodySize, false, true);
        const space = spaceWidth(m.bodySize, false, true);
        for (const line of lines) {
          if (y + m.bodyLine > limit() && y > contentTop) {
            if (col === 0) {
              finishCol();
              col = 1;
              y = contentTop;
            } else {
              overflow = true;
            }
          }
          if (words) pushBrokenLine(words, line, colX(col), y, COL_W, m.bodySize, false, true, "#14151A", "left", space);
          y += m.bodyLine;
        }
        y += m.paraGap;
      } else if (block.kind === "equation") {
        const lines = breakLines(block.text, COL_W, m.eqSize, false, true);
        ensure(Math.max(1, lines.length) * m.eqLine);
        const space = spaceWidth(m.eqSize, false, true);
        let cy = y;
        for (const line of lines) {
          if (words) pushBrokenLine(words, line, colX(col), cy, COL_W, m.eqSize, false, true, "#14151A", "center", space);
          cy += m.eqLine;
        }
        y = cy + m.paraGap;
      } else if (block.kind === "figure") {
        const figH = block.height ?? 190;
        const capLines = block.caption ? breakLines(block.caption, COL_W, m.captionSize, false, false) : [];
        ensure(figH + (capLines.length ? 5 + capLines.length * m.captionLine : 0) + m.paraGap);
        if (figures) figures.push({ kind: block.figure, x: colX(col), y, w: COL_W, h: figH });
        y += figH;
        if (capLines.length) {
          y += 5;
          const space = spaceWidth(m.captionSize, false, false);
          for (const line of capLines) {
            if (words) pushBrokenLine(words, line, colX(col), y, COL_W, m.captionSize, false, false, "#475166", "left", space);
            y += m.captionLine;
          }
        }
        y += m.paraGap;
      } else if (block.kind === "table") {
        const capLines = block.caption ? breakLines(block.caption, COL_W, m.captionSize, false, false) : [];
        const tableH = measureTable(block, COL_W).totalHeight;
        ensure((capLines.length ? capLines.length * m.captionLine + 6 : 0) + tableH + m.paraGap);
        let cy = y;
        if (capLines.length) {
          const space = spaceWidth(m.captionSize, false, false);
          for (const line of capLines) {
            if (words) pushBrokenLine(words, line, colX(col), cy, COL_W, m.captionSize, false, false, "#14151A", "left", space);
            cy += m.captionLine;
          }
          cy += 6;
        }
        if (words && figures) cy = pushTable(words, figures, block, colX(col), cy, COL_W, true);
        else cy += tableH;
        y = cy + m.paraGap;
      }
    }
    finishCol();
    return { bottom: Math.max(col0Bottom, col1Bottom), overflow, col0: col0Bottom, col1: col1Bottom };
  }
  function layoutFlow(words: LayoutWord[], figures: Figure[], flowBlocks: Block[], contentTop: number, maxY: number): number {
    if (!flowBlocks.length) return contentTop;
    const maxAvail = maxY - contentTop;
    const targetHeight = maxAvail * 0.86;
    let chosenBody = BODY_BASE;
    let chosenFactor = 1.5;
    let fallback: { body: number; factor: number } | null = null;
    for (let bodySize = BODY_BASE; bodySize >= 13; bodySize -= 0.5) {
      const minM = flowMetrics(bodySize, 1.5);
      const totalMin = flowTotal(flowBlocks, COL_W, minM);
      if (totalMin > 2 * maxAvail) continue;
      const minRes = runFlow(flowBlocks, minM, contentTop, maxY, Math.min(maxAvail, totalMin / 2), null, null);
      const minHeight = minRes.bottom - contentTop;
      if (minRes.overflow || minHeight > maxAvail) continue;
      if (!fallback) fallback = { body: bodySize, factor: 1.5 };
      if (minHeight > targetHeight * 1.04) continue;
      chosenBody = bodySize;
      let lo = 1.5;
      let hi = 1.8;
      let best = 1.5;
      for (let i = 0; i < 14; i++) {
        const mid = (lo + hi) / 2;
        const m = flowMetrics(bodySize, mid);
        const total = flowTotal(flowBlocks, COL_W, m);
        const res = runFlow(flowBlocks, m, contentTop, maxY, Math.min(maxAvail, total / 2), null, null);
        const height = res.bottom - contentTop;
        if (!res.overflow && height <= targetHeight) {
          best = mid;
          lo = mid;
        } else {
          hi = mid;
        }
      }
      chosenFactor = best;
      fallback = null;
      break;
    }
    if (fallback) {
      chosenBody = fallback.body;
      chosenFactor = fallback.factor;
    }
    const m = flowMetrics(chosenBody, chosenFactor);
    const total = flowTotal(flowBlocks, COL_W, m);
    const res = runFlow(flowBlocks, m, contentTop, maxY, Math.min(maxAvail, total / 2), words, figures);
    return res.bottom;
  }
  function layoutPage(id: string, page: number): Layout {
    const key = `${id}:${page}`;
    const cached = layouts.get(key);
    if (cached) return cached;
    const words: LayoutWord[] = [];
    const figures: Figure[] = [];
    const doc = getDoc(id);
    const total = doc?.pageCount ?? 1;
    const title = doc?.title ?? "Document";
    addTextLines(words, `GraceRead archival facsimile · ${title.slice(0, 52)}`, MARGIN_X, 32, CONTENT_W - 70, 8.5, 11, false, false, "#475166", "left");
    addTextLines(words, `Page ${page}`, PAGE_W - MARGIN_X - 70, 32, 70, 8.5, 11, false, false, "#475166", "right");

    const blocks = contentFor(id, page);
    const flowBlocks: Block[] = [];
    let fullY = CONTENT_TOP;
    for (const block of blocks) {
      if (!block.full) {
        flowBlocks.push(block);
        continue;
      }
      if (block.kind === "title") {
        const size = block.size ?? TITLE_SIZE;
        fullY = addTextLines(words, block.text, MARGIN_X, fullY, CONTENT_W, size, size * 1.38, true, false, "#14151A", "center") + 8;
      } else if (block.kind === "subtitle") {
        const size = block.size ?? 12;
        fullY = addTextLines(words, block.text, MARGIN_X, fullY, CONTENT_W, size, size * 1.42, block.bold ?? false, false, block.color ?? "#475166", "center") + 5;
      } else if (block.kind === "heading") {
        const size = block.size ?? HEADING_SIZE;
        fullY = addTextLines(words, block.text, MARGIN_X, fullY, CONTENT_W, size, size * 1.4, true, false, "#14151A", "left") + 10;
      } else if (block.kind === "para") {
        const size = block.size ?? 15.5;
        fullY = addTextLines(words, block.text, MARGIN_X, fullY, CONTENT_W, size, size * 1.55, block.bold ?? false, block.serif ?? true, block.color ?? "#14151A", block.align ?? "left") + 14;
      } else if (block.kind === "equation") {
        fullY = addTextLines(words, block.text, MARGIN_X, fullY, CONTENT_W, 16.5, 24.5, false, true, "#14151A", "center") + 14;
      } else if (block.kind === "figure") {
        const figH = block.height ?? 240;
        figures.push({ kind: block.figure, x: MARGIN_X, y: fullY, w: CONTENT_W, h: figH });
        fullY += figH;
        if (block.caption) {
          fullY += 6;
          fullY = addTextLines(words, block.caption, MARGIN_X, fullY, CONTENT_W, CAPTION_SIZE, 16, false, false, "#475166", "left");
        }
        fullY += 14;
      } else if (block.kind === "table") {
        if (block.caption) {
          fullY = addTextLines(words, block.caption, MARGIN_X, fullY, CONTENT_W, CAPTION_SIZE, 16, false, false, "#14151A", "left") + 6;
        }
        fullY = pushTable(words, figures, block, MARGIN_X, fullY, CONTENT_W, true) + 14;
      }
    }
    const contentTop = flowBlocks.length ? fullY + 6 : fullY;
    if (flowBlocks.length) layoutFlow(words, figures, flowBlocks, contentTop, CONTENT_BOTTOM);
    addTextLines(words, `Source: ${doc?.origin ?? "Local document"}`, MARGIN_X, PAGE_H - 34, CONTENT_W - 90, 8, 10, false, false, "#475166", "left");
    addTextLines(words, `Page ${page} of ${total}`, PAGE_W - MARGIN_X - 90, PAGE_H - 34, 90, 8, 10, false, false, "#475166", "right");
    const layout = { words, figures };
    layouts.set(key, layout);
    return layout;
  }

  function drawLabel(
    ctx: CanvasRenderingContext2D,
    text: string,
    x: number,
    y: number,
    size: number,
    bold = false,
    color = "#475166",
    align: CanvasTextAlign = "center",
  ) {
    ctx.font = fontFor(size, bold, false);
    ctx.fillStyle = color;
    ctx.textAlign = align;
    ctx.textBaseline = "middle";
    ctx.fillText(text, x, y);
  }
  function drawBox(
    ctx: CanvasRenderingContext2D,
    x: number,
    y: number,
    width: number,
    height: number,
    label: string,
    fill = "#FFFEFC",
    stroke = "#14151A",
    bold = true,
  ) {
    ctx.fillStyle = fill;
    ctx.strokeStyle = stroke;
    ctx.lineWidth = 1;
    ctx.fillRect(x, y, width, height);
    ctx.strokeRect(x, y, width, height);
    const size = 10.5;
    const lines = breakLines(label, Math.max(18, width - 12), size, bold, false);
    const lineH = 13.5;
    const total = lines.length * lineH;
    let cy = y + (height - total) / 2;
    for (const line of lines) {
      const text = line.words.map((token) => token.text).join(" ");
      drawLabel(ctx, text, x + width / 2, cy + lineH / 2, size, bold, "#14151A", "center");
      cy += lineH;
    }
  }
  function drawPolylineArrow(
    ctx: CanvasRenderingContext2D,
    points: [number, number][],
    color = "#A43724",
    dashed = false,
  ) {
    if (points.length < 2) return;
    ctx.strokeStyle = color;
    ctx.fillStyle = color;
    ctx.lineWidth = 1.3;
    ctx.setLineDash(dashed ? [4, 3] : []);
    ctx.beginPath();
    ctx.moveTo(points[0][0], points[0][1]);
    for (let i = 1; i < points.length; i++) ctx.lineTo(points[i][0], points[i][1]);
    ctx.stroke();
    ctx.setLineDash([]);
    const [x1, y1] = points[points.length - 2];
    const [x2, y2] = points[points.length - 1];
    const angle = Math.atan2(y2 - y1, x2 - x1);
    ctx.beginPath();
    ctx.moveTo(x2, y2);
    ctx.lineTo(x2 - 8 * Math.cos(angle - 0.45), y2 - 8 * Math.sin(angle - 0.45));
    ctx.lineTo(x2 - 8 * Math.cos(angle + 0.45), y2 - 8 * Math.sin(angle + 0.45));
    ctx.closePath();
    ctx.fill();
  }
  function drawArrow(
    ctx: CanvasRenderingContext2D,
    x1: number,
    y1: number,
    x2: number,
    y2: number,
    color = "#A43724",
    dashed = false,
  ) {
    drawPolylineArrow(ctx, [[x1, y1], [x2, y2]], color, dashed);
  }
  function drawTableFigure(ctx: CanvasRenderingContext2D, fig: Figure) {
    const data = fig.data as { cols: number[]; rows: number[]; highlight?: number } | undefined;
    if (!data || data.cols.length < 2 || data.rows.length < 2) return;
    const { cols, rows, highlight } = data;
    const x = cols[0];
    const y = rows[0];
    const width = cols[cols.length - 1] - x;
    const height = rows[rows.length - 1] - y;
    ctx.fillStyle = "#FFFEFC";
    ctx.fillRect(x, y, width, height);
    ctx.fillStyle = "#F1EEE6";
    ctx.fillRect(x, y, width, rows[1] - y);
    if (typeof highlight === "number" && rows[highlight + 2] !== undefined) {
      ctx.fillStyle = "#FBF3EE";
      ctx.fillRect(x, rows[highlight + 1], width, rows[highlight + 2] - rows[highlight + 1]);
    }
    ctx.strokeStyle = "#14151A";
    ctx.lineWidth = 0.9;
    ctx.strokeRect(x, y, width, height);
    ctx.beginPath();
    for (let i = 1; i < cols.length - 1; i++) {
      ctx.moveTo(cols[i], y);
      ctx.lineTo(cols[i], y + height);
    }
    for (let i = 1; i < rows.length - 1; i++) {
      ctx.moveTo(x, rows[i]);
      ctx.lineTo(x + width, rows[i]);
    }
    ctx.stroke();
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(x, y);
    ctx.lineTo(x + width, y);
    ctx.moveTo(x, y + height);
    ctx.lineTo(x + width, y + height);
    ctx.moveTo(x, rows[1]);
    ctx.lineTo(x + width, rows[1]);
    ctx.stroke();
  }
  function drawFigure(ctx: CanvasRenderingContext2D, fig: Figure) {
    const { x, y, w, h } = fig;
    if (fig.kind === "table") {
      drawTableFigure(ctx, fig);
      return;
    }
    ctx.fillStyle = "#FAF8F3";
    ctx.strokeStyle = "rgba(20,21,26,0.18)";
    ctx.lineWidth = 1;
    ctx.fillRect(x, y, w, h);
    ctx.strokeRect(x, y, w, h);
    ctx.save();
    if (fig.kind === "bitcoin-coin") {
      const bw = (w - 40) / 3;
      const bh = 48;
      const by = y + 48;
      const labels = ["Owner A", "Owner B", "Owner C"];
      for (let i = 0; i < 3; i++) {
        const bx = x + 10 + i * (bw + 10);
        drawBox(ctx, bx, by, bw, bh, labels[i]);
        if (i < 2) drawArrow(ctx, bx + bw + 2, by + bh / 2, bx + bw + 8, by + bh / 2);
      }
      drawLabel(ctx, "sign(hash(previous tx) || next public key)", x + w / 2, y + 24, 10.5, true, "#14151A");
      drawLabel(ctx, "peer-to-peer transfer · no mint", x + w / 2, y + h - 16, 9.5, false);
    } else if (fig.kind === "bitcoin-tx") {
      const bw1 = w * 0.25;
      const bw2 = w * 0.32;
      const bw3 = w * 0.25;
      const bh = 50;
      const by = y + 50;
      const x1 = x + 12;
      const x2 = x1 + bw1 + 20;
      const x3 = x2 + bw2 + 20;
      drawBox(ctx, x1, by, bw1, bh, "Inputs");
      drawBox(ctx, x2, by, bw2, bh, "Transaction");
      drawBox(ctx, x3, by, bw3, bh, "Outputs");
      drawArrow(ctx, x1 + bw1 + 2, by + bh / 2, x2 - 2, by + bh / 2);
      drawArrow(ctx, x2 + bw2 + 2, by + bh / 2, x3 - 2, by + bh / 2);
      drawLabel(ctx, "prev hash + signature", x1 + bw1 / 2, by + bh + 18, 9, false);
      drawLabel(ctx, "verify + lock", x2 + bw2 / 2, by + bh + 18, 9, false);
      drawLabel(ctx, "value + public key", x3 + bw3 / 2, by + bh + 18, 9, false);
      drawLabel(ctx, "Inputs are spent once; outputs carry ownership", x + w / 2, y + 24, 10.5, true, "#14151A");
    } else if (fig.kind === "bitcoin-timestamp") {
      const bw = (w - 40) / 3;
      const bh = 46;
      const by = y + 56;
      const labels = ["Block n-1", "Block n", "Block n+1"];
      for (let i = 0; i < 3; i++) {
        const bx = x + 10 + i * (bw + 10);
        drawBox(ctx, bx, by, bw, bh, labels[i]);
        if (i < 2) drawArrow(ctx, bx + bw + 2, by + bh / 2, bx + bw + 8, by + bh / 2);
      }
      drawLabel(ctx, "Each block commits to the previous block hash", x + w / 2, y + 24, 10.5, true, "#14151A");
      drawLabel(ctx, "widely published hash · public ordering", x + w / 2, y + h - 16, 9.5, false);
    } else if (fig.kind === "bitcoin-pow") {
      const bh = 46;
      const top = y + 58;
      const bw1 = w * 0.32;
      const bw2 = w * 0.24;
      const bw3 = w * 0.26;
      const x1 = x + 8;
      const x2 = x1 + bw1 + 14;
      const x3 = x2 + bw2 + 14;
      drawBox(ctx, x1, top, bw1, bh, "Header + nonce");
      drawBox(ctx, x2, top, bw2, bh, "SHA-256");
      drawBox(ctx, x3, top, bw3, bh, "000... < target");
      drawArrow(ctx, x1 + bw1 + 2, top + bh / 2, x2 - 2, top + bh / 2);
      drawArrow(ctx, x2 + bw2 + 2, top + bh / 2, x3 - 2, top + bh / 2);
      drawPolylineArrow(ctx, [
        [x2 + bw2 / 2, top + bh + 2],
        [x2 + bw2 / 2, top + bh + 34],
        [x1 + bw1 / 2, top + bh + 34],
        [x1 + bw1 / 2, top + bh + 2],
      ]);
      drawLabel(ctx, "increment nonce", x + w / 2, top + bh + 46, 9.5, false);
      drawLabel(ctx, "Proof-of-work: many trials, one verification", x + w / 2, y + 24, 10.5, true, "#14151A");
    } else if (fig.kind === "bitcoin-network") {
      const cx = x + w / 2;
      const cy = y + h / 2 + 6;
      drawBox(ctx, cx - 58, cy - 24, 116, 48, "P2P network");
      const nodes: [number, number, string][] = [
        [x + 52, y + 36, "Node"],
        [x + w - 52, y + 36, "Node"],
        [x + 52, y + h - 34, "Node"],
        [x + w - 52, y + h - 34, "Node"],
      ];
      nodes.forEach(([nx, ny, label]) => drawBox(ctx, nx - 34, ny - 16, 68, 32, label));
      drawArrow(ctx, x + 86, y + 36, cx - 60, cy - 10);
      drawArrow(ctx, x + w - 86, y + 36, cx + 60, cy - 10);
      drawArrow(ctx, x + 86, y + h - 34, cx - 60, cy + 10);
      drawArrow(ctx, x + w - 86, y + h - 34, cx + 60, cy + 10);
      drawLabel(ctx, "Broadcast transactions and blocks", x + w / 2, y + 18, 10.5, true, "#14151A");
    } else if (fig.kind === "bitcoin-reward") {
      const bw1 = w * 0.34;
      const bw2 = w * 0.30;
      const bw3 = w * 0.34;
      drawBox(ctx, x + 18, y + 50, bw1, 46, "Block reward");
      drawBox(ctx, x + w - 18 - bw2, y + 50, bw2, 46, "Fees");
      drawBox(ctx, x + (w - bw3) / 2, y + 120, bw3, 42, "Miner");
      drawArrow(ctx, x + 18 + bw1 + 2, y + 73, x + (w - bw3) / 2 - 2, y + 132);
      drawArrow(ctx, x + w - 18 - bw2 - 2, y + 73, x + (w + bw3) / 2 + 2, y + 132);
      drawLabel(ctx, "Honest extension earns reward + fees", x + w / 2, y + 22, 10.5, true, "#14151A");
      drawLabel(ctx, "eventually fee-funded · inflation free", x + w / 2, y + h - 14, 9.5, false);
    } else if (fig.kind === "bitcoin-merkle") {
      const cx = x + w / 2;
      drawBox(ctx, cx - 80, y + 16, 160, 30, "Block header · Merkle root");
      const midY = y + 70;
      const leafY = y + 124;
      const midX = [cx - 52, cx + 52];
      midX.forEach((mx, i) => {
        drawBox(ctx, mx - 36, midY, 72, 26, `H${i}`);
        ctx.strokeStyle = "#14151A";
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(mx, midY);
        ctx.lineTo(cx, y + 46);
        ctx.stroke();
      });
      const leafX = [cx - 120, cx - 40, cx + 40, cx + 120];
      leafX.forEach((lx, i) => {
        drawBox(ctx, lx - 26, leafY, 52, 24, `Tx${i + 1}`);
        ctx.strokeStyle = "#14151A";
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(lx, leafY);
        ctx.lineTo(midX[i < 2 ? 0 : 1], midY + 26);
        ctx.stroke();
      });
      drawLabel(ctx, "Pruned branches still verify against the root", x + w / 2, y + h - 14, 9.5, false);
    } else if (fig.kind === "bitcoin-spv") {
      drawBox(ctx, x + 14, y + 54, 150, 54, "Block headers (80 B)");
      drawBox(ctx, x + w - 164, y + 54, 150, 54, "Merkle branch");
      drawBox(ctx, x + w / 2 - 70, y + 128, 140, 42, "Transaction");
      drawArrow(ctx, x + 166, y + 81, x + w - 166, y + 81);
      drawArrow(ctx, x + w - 89, y + 110, x + w / 2 + 40, y + 126);
      drawArrow(ctx, x + 89, y + 110, x + w / 2 - 40, y + 126);
      drawLabel(ctx, "Light client checks inclusion without full blocks", x + w / 2, y + 24, 10.5, true, "#14151A");
    } else if (fig.kind === "bitcoin-probability") {
      const left = x + 48;
      const right = x + w - 24;
      const top = y + 38;
      const bottom = y + h - 28;
      ctx.strokeStyle = "#14151A";
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(left, top);
      ctx.lineTo(left, bottom);
      ctx.lineTo(right, bottom);
      ctx.stroke();
      ctx.beginPath();
      for (let i = 0; i <= 60; i++) {
        const t = i / 60;
        const px = left + t * (right - left);
        const py = bottom - (bottom - top) * Math.exp(-4.2 * t);
        if (i === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      }
      ctx.strokeStyle = "#A43724";
      ctx.lineWidth = 1.6;
      ctx.stroke();
      drawLabel(ctx, "confirmations z →", (left + right) / 2, bottom + 14, 9, false);
      drawLabel(ctx, "P(catch-up)", left + 2, top - 14, 9, false, "#475166", "left");
      drawLabel(ctx, "Attacker probability decays exponentially", x + w / 2, y + 20, 10.5, true, "#14151A");
    } else if (fig.kind === "harness-arch") {
      const bw = 136;
      const bh = 64;
      const gap = 18;
      const startX = x + (w - (bw * 5 + gap * 4)) / 2;
      const boxY = y + 56;
      const labels = [
        "Builder: propose edits",
        "Deterministic compiler",
        "Hypergraph memory",
        "Frozen executor",
        "Validation scorer",
      ];
      for (let i = 0; i < 5; i++) {
        const bx = startX + i * (bw + gap);
        drawBox(ctx, bx, boxY, bw, bh, labels[i]);
        if (i < 4) drawArrow(ctx, bx + bw + 2, boxY + bh / 2, bx + bw + gap - 2, boxY + bh / 2);
      }
      const builderX = startX + bw / 2;
      const scorerX = startX + 4 * (bw + gap) + bw / 2;
      drawPolylineArrow(ctx, [
        [scorerX, boxY + bh + 2],
        [scorerX, boxY + bh + 78],
        [builderX, boxY + bh + 78],
        [builderX, boxY + bh + 2],
      ]);
      drawLabel(ctx, "failure feedback drives the next generation", x + w / 2, y + h - 22, 10, false);
      drawLabel(ctx, "Figure 1 · HarnessKG evolution loop", x + w / 2, y + 22, 11, true, "#14151A");
    } else if (fig.kind === "harness-evolution") {
      drawLabel(ctx, "Figure 2 · Failure-driven mutation, recombination and staged pruning", x + w / 2, y + 22, 11, true, "#14151A");
      drawBox(ctx, x + 14, y + 54, 150, 54, "Failure traces");
      drawBox(ctx, x + 208, y + 54, 150, 54, "Failure-driven mutation");
      drawBox(ctx, x + 402, y + 54, 200, 54, "Candidate pool H1 H2 H3");
      drawArrow(ctx, x + 166, y + 81, x + 206, y + 81);
      drawArrow(ctx, x + 360, y + 81, x + 400, y + 81);
      drawBox(ctx, x + 14, y + 144, 170, 54, "Complementary merge");
      drawBox(ctx, x + 224, y + 144, 170, 54, "Staged pruning");
      drawBox(ctx, x + 434, y + 144, 190, 54, "Promoted hypergraph");
      drawArrow(ctx, x + 186, y + 171, x + 222, y + 171);
      drawArrow(ctx, x + 396, y + 171, x + 432, y + 171);
      drawPolylineArrow(ctx, [
        [x + 502, y + 110],
        [x + 502, y + 126],
        [x + 99, y + 126],
        [x + 99, y + 142],
      ]);
      drawLabel(ctx, "fixed evaluation budget", x + 309, y + h - 18, 9.5, false);
    } else if (fig.kind === "backprop") {
      const cy = y + h / 2;
      const xs = [x + 36, x + w * 0.38, x + w * 0.62, x + w - 42];
      const labels = ["x", "f(x)", "g(f)", "Loss"];
      xs.forEach((nx, i) => drawBox(ctx, nx - 24, cy - 20, 48, 40, labels[i]));
      for (let i = 0; i < xs.length - 1; i++) {
        drawArrow(ctx, xs[i] + 25, cy - 8, xs[i + 1] - 26, cy - 8);
        drawArrow(ctx, xs[i + 1] - 26, cy + 10, xs[i] + 25, cy + 10, "#A43724", true);
      }
      drawLabel(ctx, "Forward values →   ← backward gradients", x + w / 2, y + h - 14, 9.5, false);
    } else {
      drawBox(ctx, x + w * 0.25, y + h * 0.3, w * 0.5, 42, "Diagram");
    }
    ctx.restore();
  }

  function pageCanvas(id: string, page: number, cssWidth: number, pixelRatio = 2): HTMLCanvasElement {
    const layout = layoutPage(id, page);
    const ratio = Math.max(2, Math.min(3, pixelRatio));
    const pixelWidth = Math.max(1, Math.round(cssWidth * ratio));
    const pixelHeight = Math.round(pixelWidth * PAGE_H / PAGE_W);
    const canvas = document.createElement("canvas");
    canvas.width = pixelWidth;
    canvas.height = pixelHeight;
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("Canvas unavailable");
    const scale = pixelWidth / PAGE_W;
    ctx.setTransform(scale, 0, 0, scale, 0, 0);
    ctx.fillStyle = "#FFFEFC";
    ctx.fillRect(0, 0, PAGE_W, PAGE_H);
    ctx.strokeStyle = "rgba(20,21,26,0.12)";
    ctx.lineWidth = 0.8;
    ctx.strokeRect(0.5, 0.5, PAGE_W - 1, PAGE_H - 1);
    for (const figure of layout.figures) drawFigure(ctx, figure);
    ctx.textAlign = "left";
    ctx.textBaseline = "alphabetic";
    for (const word of layout.words) {
      ctx.font = fontFor(word.size, word.bold, word.serif);
      ctx.fillStyle = word.color;
      const x = word.rect[0] * PAGE_W;
      const top = word.rect[1] * PAGE_H;
      ctx.fillText(word.text, x, top + word.size * 0.9);
    }
    return canvas;
  }
  function canvasToBuffer(canvas: HTMLCanvasElement): ArrayBuffer {
    const dataUrl = canvas.toDataURL("image/png");
    const binary = atob(dataUrl.slice(dataUrl.indexOf(",") + 1));
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
    return bytes.buffer;
  }
  function renderPageBuffer(id: string, page: number, scale?: number): ArrayBuffer {
    const factor = typeof scale === "number" && Number.isFinite(scale) && scale > 0 ? scale : 1;
    const cssWidth = Math.max(120, Math.round(PAGE_W * factor));
    const dpr = typeof window !== "undefined" && Number.isFinite(window.devicePixelRatio) ? window.devicePixelRatio : 2;
    const pixelRatio = Math.max(2, Math.min(3, dpr));
    const pixelWidth = Math.round(cssWidth * pixelRatio);
    const key = `${id}:${page}:${pixelWidth}`;
    const cached = pageBuffers.get(key);
    if (cached) return cached.slice(0);
    const buffer = canvasToBuffer(pageCanvas(id, page, cssWidth, pixelRatio));
    pageBuffers.set(key, buffer);
    return buffer.slice(0);
  }
  function renderThumbnail(id: string): AnyRecord | null {
    const cached = thumbnailCache.get(id);
    if (cached) return cached;
    if (!getDoc(id)) return null;
    const dpr = typeof window !== "undefined" && Number.isFinite(window.devicePixelRatio) ? window.devicePixelRatio : 2;
    const pixelRatio = Math.max(2, Math.min(3, dpr));
    const canvas = pageCanvas(id, 1, 420, pixelRatio);
    const thumbnail = { dataUrl: canvas.toDataURL("image/png"), width: canvas.width, height: canvas.height };
    thumbnailCache.set(id, thumbnail);
    return thumbnail;
  }

  function evidenceFor(page: number, phrase: string): AnyRecord {
    const words = layoutPage(DEMO_DOCUMENT, page).words;
    const target = tokenize(phrase);
    const normalized = words.map((word) => normalizeToken(word.text));
    let start = -1;
    for (let i = 0; i + target.length <= normalized.length; i++) {
      let matched = true;
      for (let j = 0; j < target.length; j++) {
        if (normalized[i + j] !== target[j]) {
          matched = false;
          break;
        }
      }
      if (matched) {
        start = i;
        break;
      }
    }
    // A missing reference invalidates the sample edition. Direct reading remains available.
    if (start < 0 || !target.length) throw new Error("Sample evidence is unavailable on page " + page + ".");
    const end = start + target.length;
    return { page, range: [start, end], quote: words.slice(start, end).map((word) => word.text).join(" ") };
  }

  function buildTopologySvg(blueprint: AnyRecord): string {
    const width = 940;
    const height = 288;
    const boxW = 170;
    const boxH = 64;
    const positions = new Map<string, { x: number; y: number }>();
    blueprint.nodes.forEach((node: AnyRecord, index: number) => {
      const col = index % 4;
      const row = Math.floor(index / 4);
      positions.set(node.id, { x: 40 + col * (boxW + 60) + boxW / 2, y: 40 + row * (boxH + 80) + boxH / 2 });
    });
    let svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}" preserveAspectRatio="xMidYMid meet" role="img" aria-label="${escapeXml(blueprint.title)}" class="gr-topology gr-mode-stage" data-render-mode="stage">`;
    svg += '<defs><marker id="arrow" viewBox="0 0 8 8" refX="7.5" refY="4" markerWidth="7" markerHeight="7" markerUnits="strokeWidth" orient="auto"><path d="M0,0 L8,4 L0,8 L2.2,4 Z" fill="#14151A"/></marker></defs>';
    for (const node of blueprint.nodes) {
      const center = positions.get(node.id)!;
      const x = center.x - boxW / 2;
      const y = center.y - boxH / 2;
      svg += `<g class="gr-node gr-node-primary" data-kind="node" data-node-id="${escapeXml(node.id)}" data-label="${escapeXml(node.label)}" data-status="demonstrated">`;
      svg += `<rect class="gr-node-box" x="${x.toFixed(1)}" y="${y.toFixed(1)}" width="${boxW}" height="${boxH}" fill="#FFFEFC" stroke="#14151A" stroke-width="1"/>`;
      svg += `<text class="gr-node-label" x="${center.x.toFixed(1)}" y="${(center.y + 5).toFixed(1)}" text-anchor="middle" font-family="Inter, sans-serif" font-size="14" fill="#14151A">${escapeXml(node.label)}</text>`;
      svg += "</g>";
    }
    blueprint.edges.forEach((edge: AnyRecord, index: number) => {
      const from = positions.get(edge.from)!;
      const to = positions.get(edge.to)!;
      const dx = to.x - from.x;
      const dy = to.y - from.y;
      let x1 = from.x;
      let y1 = from.y;
      let x2 = to.x;
      let y2 = to.y;
      if (Math.abs(dx) >= Math.abs(dy)) {
        x1 = from.x + (dx >= 0 ? boxW / 2 : -boxW / 2);
        x2 = to.x + (dx >= 0 ? -boxW / 2 : boxW / 2);
      } else {
        y1 = from.y + (dy >= 0 ? boxH / 2 : -boxH / 2);
        y2 = to.y + (dy >= 0 ? -boxH / 2 : boxH / 2);
      }
      const cx1 = x1 + (x2 - x1) * 0.35;
      const cy1 = y1;
      const cx2 = x1 + (x2 - x1) * 0.65;
      const cy2 = y2;
      const midX = (x1 + x2) / 2;
      const midY = (y1 + y2) / 2;
      svg += `<g class="gr-edge gr-edge-forward" data-kind="edge" data-edge-index="${index}" data-edge-from="${escapeXml(edge.from)}" data-edge-to="${escapeXml(edge.to)}" data-edge-label="${escapeXml(edge.label)}" data-claim-id="${escapeXml(edge.claimId)}">`;
      svg += `<path class="gr-edge-path" d="M${x1.toFixed(1)},${y1.toFixed(1)} C${cx1.toFixed(1)},${cy1.toFixed(1)} ${cx2.toFixed(1)},${cy2.toFixed(1)} ${x2.toFixed(1)},${y2.toFixed(1)}" fill="none" stroke="#14151A" stroke-width="1.5" stroke-linecap="round" marker-end="url(#arrow)"/>`;
      svg += `<text class="gr-edge-label" x="${midX.toFixed(1)}" y="${midY.toFixed(1)}" text-anchor="middle" dominant-baseline="middle" font-family="Inter, sans-serif" font-size="12" fill="#14151A">${escapeXml(edge.label)}</text>`;
      svg += "</g>";
    });
    svg += "</svg>";
    return svg;
  }

  function buildBitcoinBlueprint(): AnyRecord {
    const p2 = evidenceFor(2, "We define an electronic coin as a chain of digital signatures");
    const p2b = evidenceFor(2, "Each owner transfers the coin to the next by digitally signing a hash of the previous transaction and the public key of the next owner");
    const p3 = evidenceFor(3, "A timestamp server works by taking a hash of a block of items to be timestamped and widely publishing the hash");
    const p4 = evidenceFor(4, "Proof-of-work involves scanning for a value that when hashed, such as with SHA-256, the hash begins with a number of zero bits");
    const p4b = evidenceFor(4, "The longest chain not only serves as proof of the sequence of events witnessed, but proof that it came from the largest pool of CPU power");
    const p5 = evidenceFor(5, "New transactions are broadcast to all nodes");
    const p5b = evidenceFor(5, "Nodes accept the block only if all transactions in it are valid and not already spent");
    const p6 = evidenceFor(6, "By convention, the first transaction in a block is a special transaction that starts a new coin owned by the creator of the block");
    const p6b = evidenceFor(6, "This adds an incentive for nodes to support the network");
    const p7 = evidenceFor(7, "A block header contains a hash of the previous block, a timestamp, a target and a root hash of a Merkle tree of transactions");
    const p7b = evidenceFor(7, "Old transactions can be pruned while the block header and root hash remain");
    const p8 = evidenceFor(8, "obtain the Merkle branch linking the transaction to the block it's timestamped in");
    const nodes = [
      { id: "n-coin", label: "Electronic Coin", evidence: p2 },
      { id: "n-signature", label: "Digital Signature Chain", evidence: p2b },
      { id: "n-timestamp", label: "Timestamp Server", evidence: p3 },
      { id: "n-pow", label: "Proof-of-Work", evidence: p4 },
      { id: "n-longest", label: "Longest Chain", evidence: p4b },
      { id: "n-network", label: "Network Nodes", evidence: p5 },
      { id: "n-incentive", label: "Block Reward", evidence: p6 },
      { id: "n-merkle", label: "Merkle Tree", evidence: p7 },
    ];
    const claims = [
      { id: "c1", text: "An electronic coin is a chain of digital signatures transferred directly between owners.", origin: "source", status: "demonstrated", evidence: [p2, p2b] },
      { id: "c2", text: "A timestamp server publishes a hash of a block so the data's existence can be proven later.", origin: "source", status: "demonstrated", evidence: [p3] },
      { id: "c3", text: "Proof-of-work scans for a nonce whose hash has a required number of leading zero bits.", origin: "source", status: "demonstrated", evidence: [p4] },
      { id: "c4", text: "The longest chain carries the greatest proof-of-work and is accepted as the correct record.", origin: "source", status: "asserted", evidence: [p4b] },
      { id: "c5", text: "New transactions are broadcast to all nodes and collected into candidate blocks.", origin: "source", status: "demonstrated", evidence: [p5] },
      { id: "c6", text: "Nodes accept a block only if its transactions are valid and not already spent.", origin: "source", status: "demonstrated", evidence: [p5b] },
      { id: "c7", text: "A block reward plus transaction fees gives nodes an incentive to support the network.", origin: "source", status: "asserted", evidence: [p6, p6b] },
      { id: "c8", text: "The block header commits to a Merkle root, allowing old transactions to be pruned safely.", origin: "commentary", status: "inference", evidence: [p7, p7b] },
    ];
    const edges = [
      { from: "n-coin", to: "n-signature", label: "signed by", claimId: "c1" },
      { from: "n-signature", to: "n-timestamp", label: "anchored in", claimId: "c2" },
      { from: "n-timestamp", to: "n-pow", label: "secured by", claimId: "c3" },
      { from: "n-pow", to: "n-longest", label: "selects", claimId: "c4" },
      { from: "n-network", to: "n-pow", label: "broadcasts", claimId: "c5" },
      { from: "n-longest", to: "n-network", label: "accepted by", claimId: "c6" },
      { from: "n-pow", to: "n-incentive", label: "rewards", claimId: "c7" },
      { from: "n-merkle", to: "n-longest", label: "commits to", claimId: "c8" },
    ];
    const visuals = [
      { id: "v1", kind: "topology", caption: "Electronic coins move as a chain of digital signatures.", nodeIds: ["n-coin", "n-signature"], evidence: [p2] },
      { id: "v2", kind: "topology", caption: "A timestamp server anchors each block hash into a chain.", nodeIds: ["n-signature", "n-timestamp"], evidence: [p3] },
      { id: "v3", kind: "topology", caption: "Proof-of-work selects the longest chain by accumulated work.", nodeIds: ["n-timestamp", "n-pow", "n-longest"], evidence: [p4, p4b] },
      { id: "v4", kind: "topology", caption: "Nodes broadcast transactions, prove work and accept valid blocks.", nodeIds: ["n-network", "n-pow", "n-longest"], evidence: [p5, p5b] },
      { id: "v5", kind: "topology", caption: "Block rewards and fees align miners with honest extension.", nodeIds: ["n-pow", "n-incentive"], evidence: [p6, p6b] },
      { id: "v6", kind: "topology", caption: "A Merkle root commits to transactions while old branches are pruned.", nodeIds: ["n-merkle", "n-longest"], evidence: [p7, p7b, p8] },
    ];
    const beats = [
      { id: "beat-01-chain", prose: "01 Electronic Coin Chain — A purely peer-to-peer version of electronic cash allows online payments to be sent directly from one party to another without going through a financial institution. An Electronic Coin is a chain of digital signatures, and each transfer is signed by the current owner.", claimIds: ["c1"], visualId: "v1", nodeIds: ["n-coin", "n-signature"] },
      { id: "beat-02-double-spend", prose: "02 Double-Spending & Timestamp Server — The payee cannot verify that a coin was not spent twice without a trusted authority. A Timestamp Server takes a hash of a block and publishes it; each timestamp includes the previous timestamp, forming a chain.", claimIds: ["c2"], visualId: "v2", nodeIds: ["n-signature", "n-timestamp"] },
      { id: "beat-03-proof-of-work", prose: "03 Proof-of-Work & Longest Chain — Proof-of-Work scans for a nonce whose SHA-256 hash begins with zero bits. The Longest Chain is accepted because it represents the greatest accumulated proof-of-work, so honest nodes outpace attackers.", claimIds: ["c3", "c4"], visualId: "v3", nodeIds: ["n-timestamp", "n-pow", "n-longest"] },
      { id: "beat-04-network", prose: "04 Network Consensus Steps — New transactions are broadcast to Network Nodes. Each node collects transactions into a block, finds a Proof-of-Work, broadcasts it, and Nodes accept the block only if every transaction is valid and not already spent. Nodes then extend the Longest Chain.", claimIds: ["c5", "c6"], visualId: "v4", nodeIds: ["n-network", "n-pow", "n-longest"] },
      { id: "beat-05-incentive", prose: "05 Incentive & Block Rewards — By convention the first transaction in a block creates a Block Reward for its creator. This adds an incentive for nodes to support the network, and transaction fees eventually take over as issuance ends.", claimIds: ["c7"], visualId: "v5", nodeIds: ["n-pow", "n-incentive"] },
      { id: "beat-06-merkle", prose: "06 Merkle-Tree Pruning — A block header commits to a root hash of a Merkle Tree of transactions. Old transactions can be pruned while the header and root remain, so light clients can verify payments with compact proofs.", claimIds: ["c8"], visualId: "v6", nodeIds: ["n-merkle", "n-longest"] },
    ];
    return { schemaVersion: 1, title: "Bitcoin: A Peer-to-Peer Electronic Cash System", nodes, edges, claims, visuals, beats };
  }
  let bitcoinEditionCache: AnyRecord | undefined;
  function bitcoinEdition(): AnyRecord {
    if (bitcoinEditionCache) return bitcoinEditionCache;
    const blueprint = buildBitcoinBlueprint();
    bitcoinEditionCache = {
      summary: {
        id: "ed-bitcoin-1",
        version: 1,
        scope: {
          kind: "composeFull",
          intention: "Trace how proof-of-work turns signed coins into a peer-to-peer timestamp chain",
          documentId: DEMO_DOCUMENT,
        },
        title: "Bitcoin: A Peer-to-Peer Electronic Cash System",
      },
      blueprint,
      topologySvg: buildTopologySvg(blueprint),
    };
    return bitcoinEditionCache;
  }

  function seedKeptItem(): AnyRecord {
    return {
      id: DEMO_EXAMPLE,
      kind: "explanation",
      title: "Example · Proof-of-Work & Longest Chain",
      body: "Proof-of-work scans for a nonce whose SHA-256 hash begins with zero bits. The longest chain carries the greatest accumulated work, so honest nodes outpace attackers.",
      provenance: {
        document_id: DEMO_DOCUMENT,
        edition_id: "ed-bitcoin-1",
        beat_id: "beat-03-proof-of-work",
        source_page: 4,
        word_range: null,
        citation: null,
      },
      epistemic_status: "reconstructed",
    };
  }
  function parseElements(scene: AnyRecord): AnyRecord[] {
    try {
      const parsed = JSON.parse(scene?.elements_json ?? "[]");
      return Array.isArray(parsed) ? parsed : [];
    } catch {
      return [];
    }
  }
  function projectKeptItem(item: AnyRecord, existing: AnyRecord[]): AnyRecord[] {
    const boxes = existing
      .filter((el) => el && !el.isDeleted && typeof el.x === "number" && typeof el.y === "number" && typeof el.width === "number" && typeof el.height === "number")
      .map((el) => ({ x: el.x, y: el.y, width: el.width, height: el.height }));
    const cardW = 360;
    const charsPerLine = 44;
    const text = `${item.title}\n\n${item.body}`;
    const lines = Math.max(1, text.split("\n").reduce((sum: number, part: string) => sum + Math.max(1, Math.ceil(part.length / charsPerLine)), 0));
    const textH = lines * 20;
    const cardH = Math.max(160, textH + 32);
    let x = 40;
    let y = 40;
    outer: for (let row = 0; row < 12; row++) {
      for (let col = 0; col < 3; col++) {
        const candidateX = 40 + col * 400;
        const candidateY = 40 + row * (cardH + 40);
        const overlap = boxes.some((box) => candidateX < box.x + box.width + 24 && candidateX + cardW + 24 > box.x && candidateY < box.y + box.height + 24 && candidateY + cardH + 24 > box.y);
        if (!overlap) {
          x = candidateX;
          y = candidateY;
          break outer;
        }
      }
    }
    const token = hash32(item.id).toString(36);
    const containerId = `graceread-kept-${token}-container`;
    const textId = `${containerId}-text`;
    const customData = {
      gracereadKeptId: item.id,
      documentId: item.provenance?.document_id ?? null,
      editionId: item.provenance?.edition_id ?? null,
      beatId: item.provenance?.beat_id ?? null,
      epistemicStatus: item.epistemic_status ?? null,
    };
    const container = {
      id: containerId,
      type: "rectangle",
      x, y, width: cardW, height: cardH,
      angle: 0, strokeColor: "#1f1f1f", backgroundColor: "transparent", fillStyle: "solid",
      strokeWidth: 1, strokeStyle: "solid", roughness: 0, opacity: 100, groupIds: [], frameId: null,
      roundness: null, seed: hash32(`${item.id}:container:seed`), version: 1,
      versionNonce: hash32(`${item.id}:container:nonce`), isDeleted: false,
      boundElements: [{ type: "text", id: textId }], updated: 0, link: null, locked: false, customData,
    };
    const textEl = {
      id: textId,
      type: "text",
      x: x + 16, y: y + 16, width: cardW - 32, height: textH,
      angle: 0, strokeColor: "#1f1f1f", backgroundColor: "transparent", fillStyle: "solid",
      strokeWidth: 1, strokeStyle: "solid", roughness: 0, opacity: 100, groupIds: [], frameId: null,
      roundness: null, seed: hash32(`${item.id}:text:seed`), version: 1,
      versionNonce: hash32(`${item.id}:text:nonce`), isDeleted: false, boundElements: null,
      updated: 0, link: null, locked: false, text, originalText: text,
      fontSize: 16, fontFamily: 1, textAlign: "left", verticalAlign: "top",
      containerId, lineHeight: 1.25, autoResize: true, customData,
    };
    return [container, textEl];
  }
  function defaultState(): SavedState {
    const item = seedKeptItem();
    const elements = projectKeptItem(item, []);
    return {
      positions: {},
      notes: {},
      noteSeq: 0,
      editionStates: {},
      keptItems: [item],
      scene: {
        version: 1,
        revision: 1,
        elements_json: JSON.stringify(elements),
        app_state_json: JSON.stringify({ scrollX: 0, scrollY: 0, zoom: { value: 1 }, viewBackgroundColor: "transparent", gridSize: null, files: {} }),
      },
    };
  }
  function loadState(): SavedState {
    try {
      const raw = localStorage.getItem(STORE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw);
        if (parsed && typeof parsed === "object") return { ...defaultState(), ...parsed };
      }
    } catch {
      reportTemporaryStorage();
    }
    return defaultState();
  }
  let resetting = false;
  function saveState() {
    if (resetting) return;
    try {
      localStorage.setItem(STORE_KEY, JSON.stringify(state));
    } catch {
      reportTemporaryStorage();
    }
  }
  const state: SavedState = loadState();

  resetDemoStores = () => {
    // Ignore pending canvas/position writes during reload. Only the demo owns these keys.
    resetting = true;
    layouts.clear();
    pageBuffers.clear();
    thumbnailCache.clear();
    bitcoinEditionCache = undefined;
    Object.assign(state, defaultState());
    const keys = [STORE_KEY, LEGACY_STORE_KEY, DEMO_ENTRY_KEY, "graceread.desk.categories.v1"];
    for (const doc of baseDocs) {
      keys.push("graceread.bookmarks.v1:" + doc.id);
      for (let page = 1; page <= doc.pageCount; page++)
        keys.push("graceread.ink.v1:" + doc.id + ":" + page);
    }
    for (const key of keys) localStorage.removeItem(key);
  };

  function critiqueSketch(editionId: string, beatId: string, sketchModel: AnyRecord): AnyRecord {
    const edition = bitcoinEdition();
    const blueprint = edition.blueprint;
    const beat = blueprint.beats.find((item: AnyRecord) => item.id === beatId);
    if (!beat) throw new Error("The requested edition beat was not found in this edition.");
    const visual = blueprint.visuals.find((item: AnyRecord) => item.id === beat.visualId);
    const eligible = new Set<string>([...beat.nodeIds, ...(visual?.nodeIds ?? [])]);
    const bpNodes = blueprint.nodes.filter((node: AnyRecord) => eligible.has(node.id));
    const bpEdges = blueprint.edges.filter((edge: AnyRecord) => eligible.has(edge.from) && eligible.has(edge.to));
    const userNodes = Array.isArray(sketchModel.nodes) ? sketchModel.nodes : [];
    const userEdges = Array.isArray(sketchModel.edges) ? sketchModel.edges : [];
    const userNodeLabel = (id: string) => userNodes.find((node: AnyRecord) => node.id === id)?.label ?? id;
    const nodeFindingList: AnyRecord[] = [];
    const edgeFindingList: AnyRecord[] = [];
    const matchedUserNodes = new Set<string>();
    const summary = {
      alignedNodes: 0, missingCoreConcepts: 0, unsupportedNodeAdditions: 0, epistemicNodeMismatches: 0,
      alignedEdges: 0, reversedDependencies: 0, missingLinks: 0, unsupportedEdgeAdditions: 0, epistemicEdgeMismatches: 0,
    };
    const claimStatus = (id: string) => blueprint.claims.find((claim: AnyRecord) => claim.id === id)?.status ?? "asserted";
    for (const node of bpNodes) {
      const match = userNodes.find((user: AnyRecord) => normalizeToken(user.label) === normalizeToken(node.label));
      if (match) matchedUserNodes.add(match.id);
      const classification = match ? "aligned" : "missingCoreConcept";
      if (match) summary.alignedNodes++;
      else summary.missingCoreConcepts++;
      nodeFindingList.push({
        classification,
        blueprintNodeId: node.id,
        userNodeId: match?.id ?? null,
        label: node.label,
        sourceAnchors: [{ page: node.evidence.page, range: node.evidence.range, quote: node.evidence.quote }],
        epistemicMismatch: false,
        userConfidence: match?.confidence ?? null,
        sourceStatus: "asserted",
        userNote: match?.note ?? null,
      });
    }
    for (const user of userNodes) {
      if (matchedUserNodes.has(user.id)) continue;
      summary.unsupportedNodeAdditions++;
      nodeFindingList.push({
        classification: "unsupportedAddition",
        blueprintNodeId: null,
        userNodeId: user.id,
        label: user.label,
        sourceAnchors: [],
        epistemicMismatch: false,
        userConfidence: user.confidence ?? null,
        sourceStatus: null,
        userNote: user.note ?? null,
      });
    }
    const matchedUserEdges = new Set<string>();
    const resolved: AnyRecord[] = [];
    for (let index = 0; index < bpEdges.length; index++) {
      const edge = bpEdges[index];
      const fromLabel = normalizeToken(bpNodes.find((node: AnyRecord) => node.id === edge.from)?.label ?? edge.from);
      const toLabel = normalizeToken(bpNodes.find((node: AnyRecord) => node.id === edge.to)?.label ?? edge.to);
      const label = normalizeToken(edge.label);
      let match: AnyRecord | undefined;
      let reversed = false;
      for (const user of userEdges) {
        const uf = normalizeToken(userNodeLabel(user.from));
        const ut = normalizeToken(userNodeLabel(user.to));
        const ul = normalizeToken(user.label);
        if (uf === fromLabel && ut === toLabel && ul === label) {
          match = user;
          break;
        }
        if (uf === toLabel && ut === fromLabel && ul === label) {
          match = user;
          reversed = true;
        }
      }
      if (match) matchedUserEdges.add(match.id);
      const classification = match ? (reversed ? "reversedDependency" : "aligned") : "missingLink";
      if (classification === "aligned") summary.alignedEdges++;
      else if (classification === "reversedDependency") summary.reversedDependencies++;
      else summary.missingLinks++;
      const claim = blueprint.claims.find((item: AnyRecord) => item.id === edge.claimId);
      const anchors = (claim?.evidence ?? []).map((evidence: AnyRecord) => ({ page: evidence.page, range: evidence.range, quote: evidence.quote }));
      edgeFindingList.push({
        classification,
        blueprintEdgeId: `blueprint-edge-${index}`,
        userEdgeId: match?.id ?? null,
        blueprintFrom: edge.from,
        blueprintTo: edge.to,
        userFrom: match?.from ?? null,
        userTo: match?.to ?? null,
        label: edge.label,
        sourceAnchors: anchors,
        epistemicMismatch: false,
        userConfidence: match?.confidence ?? null,
        sourceStatus: claimStatus(edge.claimId),
        userNote: match?.note ?? null,
      });
      if (classification !== "aligned") {
        resolved.push({
          kind: classification,
          userItemId: match?.id ?? null,
          blueprintItemId: `blueprint-edge-${index}`,
          summary: classification === "reversedDependency"
            ? `Reverse the dependency for ${edge.label}.`
            : `Add the missing link ${edge.label} between ${edge.from} and ${edge.to}.`,
          sourceAnchors: anchors,
          includedInReconstruction: true,
        });
      }
    }
    for (const user of userEdges) {
      if (matchedUserEdges.has(user.id)) continue;
      summary.unsupportedEdgeAdditions++;
      edgeFindingList.push({
        classification: "unsupportedAddition",
        blueprintEdgeId: null,
        userEdgeId: user.id,
        blueprintFrom: null,
        blueprintTo: null,
        userFrom: user.from,
        userTo: user.to,
        label: user.label,
        sourceAnchors: [],
        epistemicMismatch: false,
        userConfidence: user.confidence ?? null,
        sourceStatus: null,
        userNote: user.note ?? null,
      });
    }
    for (const finding of nodeFindingList) {
      if (finding.classification === "missingCoreConcept") {
        resolved.push({
          kind: "missingCoreConcept",
          userItemId: null,
          blueprintItemId: finding.blueprintNodeId,
          summary: `Include the core concept ${finding.label}.`,
          sourceAnchors: finding.sourceAnchors,
          includedInReconstruction: true,
        });
      }
    }
    const reconstruction = {
      schemaVersion: 1,
      editionId,
      beatId,
      nodes: bpNodes.map((node: AnyRecord) => ({
        id: node.id,
        label: node.label,
        status: "asserted",
        sourceAnchors: [{ page: node.evidence.page, range: node.evidence.range, quote: node.evidence.quote }],
        corrections: [],
      })),
      edges: bpEdges.map((edge: AnyRecord, index: number) => {
        const claim = blueprint.claims.find((item: AnyRecord) => item.id === edge.claimId);
        return {
          id: `reconstruction-edge-${index}`,
          from: edge.from,
          to: edge.to,
          label: edge.label,
          status: claimStatus(edge.claimId),
          sourceAnchors: (claim?.evidence ?? []).map((evidence: AnyRecord) => ({ page: evidence.page, range: evidence.range, quote: evidence.quote })),
          corrections: [],
        };
      }),
      resolvedMisconceptions: resolved,
    };
    return {
      overlay: {
        schemaVersion: 1,
        editionId,
        beatId,
        nodeFindings: nodeFindingList,
        edgeFindings: edgeFindingList,
        summary,
        cleanReconstruction: reconstruction,
      },
      reconstruction,
    };
  }

  function emitEvent(event: string, payload: any) {
    const ids = listeners.get(event);
    if (!ids) return;
    for (const id of [...ids]) {
      const callback = callbacks.get(id);
      if (callback) callback({ event, id, payload });
    }
  }
  function transformCallback(callback?: (data: any) => any, once = false): number {
    const id = nextCallback++;
    callbacks.set(id, (data) => {
      if (once) callbacks.delete(id);
      return callback?.(data);
    });
    return id;
  }
  function unregisterCallback(id: number) {
    callbacks.delete(id);
  }
  function searchDocument(id: string, query: string): AnyRecord {
    const doc = getDoc(id);
    if (!doc) return { hits: [], truncated: false };
    const needle = query.trim().toLowerCase();
    if (!needle) return { hits: [], truncated: false };
    const hits: AnyRecord[] = [];
    let truncated = false;
    for (let page = 1; page <= doc.pageCount; page++) {
      const words = layoutPage(id, page).words.map((word) => word.text);
      const foldedWords = words.map((word) => word.toLowerCase());
      const folded = foldedWords.join(" ");
      let from = 0;
      while (true) {
        const at = folded.indexOf(needle, from);
        if (at < 0) break;
        if (hits.length >= 250) {
          truncated = true;
          break;
        }
        let cursor = 0;
        let start = 0;
        for (let i = 0; i < foldedWords.length; i++) {
          if (cursor >= at) {
            start = i;
            break;
          }
          cursor += foldedWords[i].length + 1;
        }
        let endCursor = 0;
        let end = start;
        for (let i = 0; i < foldedWords.length; i++) {
          endCursor += foldedWords[i].length + (i ? 1 : 0);
          if (endCursor >= at + needle.length) {
            end = i + 1;
            break;
          }
        }
        const snippet = words.slice(Math.max(0, start - 4), Math.min(words.length, end + 6)).join(" ").slice(0, 300);
        hits.push({ anchor: { page, range: [start, end] }, snippet });
        from = at + Math.max(1, needle.length);
      }
      if (truncated) break;
    }
    return { hits, truncated };
  }

  async function handleInvoke(cmd: string, args: AnyRecord = {}): Promise<any> {
    if (cmd.startsWith("plugin:event|")) {
      if (cmd === "plugin:event|listen") {
        const set = listeners.get(args.event) ?? new Set<number>();
        set.add(args.handler);
        listeners.set(args.event, set);
        return args.handler;
      }
      if (cmd === "plugin:event|unlisten") {
        listeners.get(args.event)?.delete(args.eventId);
        return null;
      }
      if (cmd === "plugin:event|emit" || cmd === "plugin:event|emit_to") {
        emitEvent(args.event, args.payload);
        return null;
      }
    }
    if (cmd === "plugin:window|close" || cmd === "plugin:window|destroy" || cmd === "plugin:resources|close") return null;
    if (cmd === "plugin:opener|open_url") {
      window.open(args.url, "_blank", "noopener,noreferrer");
      return null;
    }
    switch (cmd) {
      case "ambient":
        return null;
      case "export_annotations":
        return typeof args.data === "string" ? args.data : JSON.stringify(args.data ?? {});
      case "sarvam_status":
        return false;
      case "list_documents":
        return baseDocs.map(sourceFor);
      case "read_page": {
        const layout = layoutPage(args.id, args.page);
        return {
          words: layout.words.map((word) => ({ text: word.text, rect: word.rect })),
          sparse: false,
          transcription: null,
        };
      }
      case "render_page":
        return renderPageBuffer(args.id, args.page, args.scale);
      case "render_plate_thumbnail":
        return renderThumbnail(args.documentId);
      case "save_position":
        state.positions[args.id] = { page: args.page, offset: args.offset };
        saveState();
        return null;
      case "search_document":
        return searchDocument(args.id, args.query ?? "");
      case "list_notes":
        return state.notes[args.id] ?? [];
      case "save_note": {
        const list = state.notes[args.id] ?? [];
        const anchor = args.anchor ?? { page: 1, range: null };
        let quote = "";
        if (Array.isArray(anchor.range)) {
          const words = layoutPage(args.id, anchor.page).words;
          quote = words.slice(anchor.range[0], anchor.range[1]).map((word) => word.text).join(" ");
        }
        if (args.noteId == null) {
          const note = { id: ++state.noteSeq, anchor, quote, body: args.body ?? "" };
          state.notes[args.id] = [...list, note];
        } else {
          state.notes[args.id] = list.map((note: AnyRecord) => note.id === args.noteId ? { ...note, anchor, quote, body: args.body ?? "" } : note);
        }
        saveState();
        return null;
      }
      case "delete_note":
        state.notes[args.id] = (state.notes[args.id] ?? []).filter((note: AnyRecord) => note.id !== args.noteId);
        saveState();
        return null;
      case "list_editions":
        return args.documentId === DEMO_DOCUMENT ? [bitcoinEdition().summary] : [];
      case "get_edition":
        return args.editionId === "ed-bitcoin-1" ? bitcoinEdition() : null;
      case "get_edition_state": {
        const stored = state.editionStates[args.editionId];
        if (stored) return stored;
        const edition = args.editionId === "ed-bitcoin-1" ? bitcoinEdition() : undefined;
        const beatId = edition?.blueprint?.beats?.[0]?.id ?? "beat-01-chain";
        return { beatId, offset: 0, selectedNodeId: null, selectedEdgeIndex: null, expandedBeatIds: [], guidanceSnoozed: false, revision: 0 };
      }
      case "save_edition_state": {
        const expected = Number(args.state?.revision ?? 0);
        const saved = { ...args.state, revision: expected + 1 };
        state.editionStates[args.editionId] = saved;
        saveState();
        return saved;
      }
      case "list_jobs":
        return [];
      case "kept_list_items":
        return state.keptItems;
      case "kept_preview_diff": {
        const candidates = Array.isArray(args.candidates) ? args.candidates : [];
        return {
          entries: candidates.map((candidate: AnyRecord) => {
            const existing = state.keptItems.find((item) => item.id === candidate.id);
            return { proposed: candidate, classification: existing ? { Refined: { previous: existing } } : "Added" };
          }),
        };
      }
      case "kept_commit_card": {
        const candidates = Array.isArray(args.candidates) ? args.candidates : [];
        const selectedIds = Array.isArray(args.selectedIds) ? args.selectedIds : [];
        const chosen = candidates.filter((candidate: AnyRecord) => selectedIds.includes(candidate.id));
        for (const candidate of chosen) {
          const index = state.keptItems.findIndex((item) => item.id === candidate.id);
          if (index >= 0) state.keptItems[index] = { ...candidate };
          else state.keptItems.push({ ...candidate });
        }
        let elements = parseElements(state.scene);
        for (const candidate of chosen) {
          const item = state.keptItems.find((entry) => entry.id === candidate.id) ?? candidate;
          const filtered = elements.filter((element) => element?.customData?.gracereadKeptId !== item.id);
          elements = [...filtered, ...projectKeptItem(item, filtered)];
        }
        const scene = {
          ...state.scene,
          revision: (state.scene?.revision ?? 0) + 1,
          elements_json: JSON.stringify(elements),
        };
        state.scene = scene;
        saveState();
        return { items: state.keptItems, scene };
      }
      case "kept_load_scene":
        return state.scene;
      case "kept_save_scene": {
        const snapshot = args.snapshot ?? {};
        const elements = JSON.parse(snapshot.elements_json ?? "[]");
        if (!Array.isArray(elements) || elements.some((element: AnyRecord) => !element || typeof element.id !== "string")) {
          throw new Error("The canvas snapshot is invalid.");
        }
        const revision = Math.max(Number(snapshot.revision ?? 0), Number(args.expectedRevision ?? 0)) + 1;
        const next = { ...snapshot, version: snapshot.version ?? 1, revision };
        state.scene = next;
        saveState();
        return next;
      }
      case "critique_compare_sketch":
        return critiqueSketch(args.editionId, args.beatId, args.sketchModel ?? { schemaVersion: 1, nodes: [], edges: [] });
      default:
        throw new Error("This action requires the GraceRead Linux app.");
    }
  }

  w.__TAURI_INTERNALS__ = {
    invoke: handleInvoke,
    transformCallback,
    unregisterCallback,
    convertFileSrc: (path: string) => path,
    metadata: {
      currentWindow: { label: "main" },
      currentWebview: { windowLabel: "main", label: "main" },
    },
    runCallback: (id: number, data: any) => callbacks.get(id)?.(data),
    callbacks,
  };
  w.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener: (_event: string, id: number) => callbacks.delete(id),
  };
  webDemoActive = true;
}
