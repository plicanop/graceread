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
  if (typeof window === "undefined") return;
  if (!webDemoActive && "__TAURI_INTERNALS__" in window) return;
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
    const keys: string[] = [];
    for (let index = 0; index < window.localStorage.length; index++) {
      const key = window.localStorage.key(index);
      if (key && key.startsWith("graceread.")) keys.push(key);
    }
    for (const key of keys) window.localStorage.removeItem(key);
  } catch {
    // Private browsing may reject storage access.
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
  type Figure = { kind: string; x: number; y: number; w: number; h: number };
  type Layout = { words: LayoutWord[]; figures: Figure[] };
  type Block =
    | { kind: "title" | "subtitle" | "heading" | "para" | "equation"; text: string; full?: boolean }
    | { kind: "figure"; figure: string; full?: boolean };
  type SavedState = {
    positions: Record<string, { page: number; offset: number }>;
    notes: Record<string, any[]>;
    noteSeq: number;
    editionStates: Record<string, any>;
    keptItems: any[];
    scene: any;
    jobs: any[];
    keyConnected: boolean;
    composed: Record<string, boolean>;
  };

  const w = window as unknown as AnyRecord;
  const PAGE_W = 900;
  const PAGE_H = 1224;
  const MARGIN_X = 54;
  const COL_GAP = 36;
  const COL_W = (PAGE_W - MARGIN_X * 2 - COL_GAP) / 2;
  const STORE_KEY = "graceread.webdemo.v1";

  const baseDocs: DemoDoc[] = [
    {
      id: "doc-bitcoin",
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
      id: "doc-attention",
      title: "Attention Is All You Need",
      format: "pdf",
      origin: "https://arxiv.org/abs/1706.03762",
      revision: "v7",
      eligibility: {
        triage: "full",
        chapters: [
          { title: "1 Introduction", first_page: 1, page_count: 2 },
          { title: "3 Model Architecture", first_page: 3, page_count: 5 },
          { title: "5 Results", first_page: 8, page_count: 8 },
        ],
        observations: [],
      },
      pageCount: 15,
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
  const extraDocs: DemoDoc[] = [];
  const extraContent = new Map<string, Block[]>();
  const layouts = new Map<string, Layout>();
  const pageBuffers = new Map<string, ArrayBuffer>();
  const thumbnailCache = new Map<string, any>();
  const progressMap = new Map<string, any>();
  const grants = new Map<string, any>();
  const callbacks = new Map<number, (data: any) => any>();
  const listeners = new Map<string, Set<number>>();
  let nextCallback = 1;
  let nextGrant = 1;
  let nextJob = 1;
  let voiceState: AnyRecord = {
    state: "idle",
    cursor: null,
    mic_amplitude: 0,
    capture_active: false,
    active_spoken_beat_id: null,
    playback_position: null,
    interrupted: null,
    partial_transcript: null,
    turns: [],
  };
  let silentWav = "";

  function clone<T>(value: T): T {
    return JSON.parse(JSON.stringify(value)) as T;
  }
  function allDocs(): DemoDoc[] {
    return [...baseDocs, ...extraDocs];
  }
  function getDoc(id: string): DemoDoc | undefined {
    return allDocs().find((doc) => doc.id === id);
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
    const fig = (figure: string): Block => ({ kind: "figure", figure });
    switch (page) {
      case 1:
        return [
          { kind: "title", text: "Bitcoin: A Peer-to-Peer Electronic Cash System", full: true },
          { kind: "subtitle", text: "Satoshi Nakamoto · 2008 · bitcoin.org/bitcoin.pdf", full: true },
          p("Abstract. A purely peer-to-peer version of electronic cash allows online payments to be sent directly from one party to another without going through a financial institution. Digital signatures provide part of the solution, but the main benefits are lost if a trusted third party is still required to prevent double-spending. We propose a solution to the double-spending problem using a peer-to-peer network.", true),
          h("1. Introduction"),
          p("Commerce on the Internet has come to rely almost exclusively on financial institutions serving as trusted third parties to process electronic payments. While the system works well enough for most transactions, it still suffers from the inherent weaknesses of the trust based model."),
          fig("chain"),
          p("We define an electronic coin as a chain of digital signatures. Each owner transfers the coin to the next by digitally signing a hash of the previous transaction and the public key of the next owner."),
          p("The problem with this system is that the payee cannot verify that the coin was not spent twice. A trusted third party is required to prevent double-spending, which undermines the peer-to-peer model."),
          p("The network is robust in its unstructured simplicity. Nodes work all at once with little coordination. They do not need to be identified, since messages are not routed to any particular place and only need to be delivered on a best effort basis."),
        ];
      case 2:
        return [
          h("2. Transactions"),
          p("We define an electronic coin as a chain of digital signatures. Each owner transfers the coin to the next by digitally signing a hash of the previous transaction and the public key of the next owner. A payee can verify the signatures to verify the chain of ownership."),
          fig("txchain"),
          p("The problem of course is the payee can't verify that one of the owners did not double-spend the coin. A common solution is to introduce a trusted central authority, or mint, that checks every transaction for double spending."),
          h("3. Timestamp Server"),
          p("A timestamp server works by taking a hash of a block of items to be timestamped and widely publishing the hash, such as in a newspaper or Usenet post. The timestamp proves that the data must have existed at that time, obviously, in order to get into the hash."),
          p("Each timestamp includes the previous timestamp in its hash, forming a chain, with each additional timestamp reinforcing the ones before it."),
          p("Nodes are always able to leave and rejoin the network at will, accepting the longest proof-of-work chain as proof of what happened while they were gone."),
        ];
      case 3:
        return [
          h("3. Timestamp Server"),
          p("A timestamp server works by taking a hash of a block of items to be timestamped and widely publishing the hash, such as in a newspaper or Usenet post. The timestamp proves that the data must have existed at that time, obviously, in order to get into the hash. Each timestamp includes the previous timestamp in its hash, forming a chain, with each additional timestamp reinforcing the ones before it."),
          fig("timestamp"),
          h("4. Proof-of-Work"),
          p("To implement a distributed timestamp server on a peer-to-peer basis, we will need to use a proof-of-work system similar to Adam Back's Hashcash, rather than newspaper or Usenet posts. The proof-of-work involves scanning for a value that when hashed, such as with SHA-256, the hash begins with a number of zero bits."),
          p("The average work required is exponential in the number of zero bits required and can be verified by executing a single hash."),
          p("For our timestamp network, we implement the proof-of-work by incrementing a nonce in the block until a value is found that gives the block's hash the required zero bits."),
        ];
      case 4:
        return [
          h("4. Proof-of-Work"),
          p("Proof-of-work involves scanning for a value that when hashed, such as with SHA-256, the hash begins with a number of zero bits. For our timestamp network, we implement the proof-of-work by incrementing a nonce in the block until a value is found that gives the block's hash the required zero bits."),
          fig("pow"),
          p("Once the CPU effort has been expended to make it satisfy the proof-of-work, the block cannot be changed without redoing the work. As later blocks are chained after it, the work to change the block would include redoing all the blocks after it."),
          p("The longest chain not only serves as proof of the sequence of events witnessed, but proof that it came from the largest pool of CPU power. As long as a majority of CPU power is controlled by nodes that are not cooperating to attack the network, they'll generate the longest chain and outpace attackers."),
          { kind: "equation", text: "H(block || nonce) < target" },
          p("The proof-of-work difficulty is determined by a moving average targeting an average number of blocks per hour. If blocks are generated too fast, the difficulty increases."),
        ];
      case 5:
        return [
          h("5. Network"),
          p("The network itself requires minimal structure. Messages are broadcast on a best effort basis, and nodes can leave and rejoin the network at will, accepting the longest proof-of-work chain as proof of what happened while they were gone. The steps to run the network are as follows."),
          fig("network"),
          p("New transactions are broadcast to all nodes. Each node collects new transactions into a block. Each node works on finding a difficult proof-of-work for its block. When a node finds a proof-of-work, it broadcasts the block to all nodes. Nodes accept the block only if all transactions in it are valid and not already spent. Nodes express their acceptance of the block by working on creating the next block in the chain, using the hash of the accepted block as the previous hash."),
          p("Nodes always consider the longest chain to be the correct one and will keep working on extending it. If two nodes broadcast different versions of the next block simultaneously, some nodes may receive one or the other first. In that case, they work on the first one they received, but save the other branch in case it becomes longer."),
          p("New transaction broadcasts do not necessarily need to reach all nodes. As long as they reach many nodes, they will get into a block before long. Block broadcasts are also tolerant of dropped messages."),
        ];
      case 6:
        return [
          h("6. Incentive"),
          p("By convention, the first transaction in a block is a special transaction that starts a new coin owned by the creator of the block. This adds an incentive for nodes to support the network, and provides a way to initially distribute coins into circulation, since there is no central authority to issue them."),
          fig("reward"),
          p("The steady addition of a constant amount of new coins is analogous to gold miners expending resources to add gold to circulation. In our case, it is CPU time and electricity that is expended. The incentive can also be funded with transaction fees."),
          p("If the output value of a transaction is less than its input value, the difference is a transaction fee that is added to the incentive value of the block containing the transaction. Once a predetermined number of coins have entered circulation, the incentive can transition entirely to transaction fees and be completely inflation free."),
          { kind: "equation", text: "incentive = block_reward + sum(fees)" },
          p("The incentive may help encourage nodes to stay honest. If a greedy attacker is able to assemble more CPU power than all the honest nodes, he would have to choose between using it to defraud people by stealing back his payments, or using it to generate new coins."),
        ];
      case 7:
        return [
          h("7. Reclaiming Disk Space"),
          p("Once the latest transaction in a coin is buried under enough blocks, the spent transactions before it can be discarded to save disk space. To facilitate this without breaking the block's hash, transactions are hashed in a Merkle tree, with only the root hash included in the block header."),
          fig("merkle"),
          p("A block header contains a hash of the previous block, a timestamp, a target and a root hash of a Merkle tree of transactions. Old transactions can be pruned while the block header and root hash remain, preserving the integrity of the chain."),
          p("A Merkle tree is a binary tree of hashes that commits to every transaction in the block. A block with a header of only 80 bytes can be verified by light clients without downloading the entire chain."),
          p("The block header is hashed repeatedly with a nonce to produce a proof-of-work. The root hash binds every transaction into the header without requiring the full transaction list to verify a single payment."),
        ];
      case 8:
        return [
          h("8. Simplified Payment Verification"),
          p("It is possible to verify payments without running a full network node. A user only needs to keep a copy of the block headers of the longest proof-of-work chain, which he can get by querying network nodes until he's convinced he has the longest chain, and obtain the Merkle branch linking the transaction to the block it's timestamped in."),
          fig("merkle"),
          h("9. Combining and Splitting Value"),
          p("Although it would be possible to handle coins individually, it would be unwieldy to make a separate transaction for every cent in a transfer. To allow value to be split and combined, transactions contain multiple inputs and outputs."),
          p("Normally there will be either a single input from a larger previous transaction or multiple inputs combining smaller amounts, and at most two outputs: one for the payment, and one returning the change, if any, back to the sender."),
          p("A transaction that spends multiple inputs and creates two outputs is still a single atomic update. The chain of signatures proves ownership, while the Merkle branch proves inclusion in a block."),
        ];
      default:
        return [
          h("10. Privacy"),
          p("The traditional banking model achieves a level of privacy by limiting access to information to the parties involved and the trusted third party. The necessity to announce all transactions publicly precludes this method, but privacy can still be maintained by breaking the flow of information in another place: by keeping public keys anonymous."),
          h("11. Calculations"),
          { kind: "equation", text: "lambda = z * (q / p)^z" },
          p("We consider the scenario of an attacker trying to generate an alternate chain faster than the honest chain. The probability that the attacker can catch up drops exponentially as the number of blocks the attacker has to catch up with increases."),
          h("12. Conclusion"),
          p("We have proposed a system for electronic transactions without relying on trust. We started with the usual framework of coins made from digital signatures, which provides strong control of ownership, but is incomplete without a way to prevent double-spending. To solve this, we proposed a peer-to-peer network using proof-of-work to record a public history of transactions that quickly becomes computationally impractical for an attacker to change."),
          p("References: S. Nakamoto, Bitcoin: A Peer-to-Peer Electronic Cash System, 2008. A. Back, Hashcash - A Denial of Service Counter-Measure, 2002."),
        ];
    }
  }

  const attentionSections = [
    ["1. Introduction", "Recurrent neural networks, long short-term memory and gated recurrent neural networks in particular, have been firmly established as state of the art approaches in sequence modeling and transduction problems such as language modeling and machine translation. The Transformer allows modeling of dependencies without regard to their distance in the input or output sequences."],
    ["2. Background", "The goal of reducing sequential computation also forms the foundation of the Extended Neural GPU, ByteNet and ConvS2S, all of which use convolutional neural networks as basic building block, computing hidden representations in parallel for all input and output positions."],
    ["3. Model Architecture", "Most competitive neural sequence transduction models have an encoder-decoder structure. The encoder maps an input sequence of symbol representations to a sequence of continuous representations. The decoder generates an output sequence one element at a time."],
    ["3.1 Encoder and Decoder Stacks", "The encoder is composed of a stack of six identical layers. Each layer has two sub-layers: multi-head self-attention and a simple, position-wise fully connected feed-forward network. Residual connections and layer normalization surround each sub-layer."],
    ["3.2 Attention", "An attention function can be described as mapping a query and a set of key-value pairs to an output, where the query, keys, values and output are all vectors. The output is computed as a weighted sum of the values, where the weight assigned to each value is computed by a compatibility function of the query with the corresponding key."],
    ["3.2.3 Multi-Head Attention", "Instead of performing a single attention function with model-dimensional keys, values and queries, we found it beneficial to linearly project the queries, keys and values h times with different learned linear projections."],
    ["3.5 Positional Encoding", "Since our model contains no recurrence and no convolution, in order for the model to make use of the order of the sequence, we must inject some information about the relative or absolute position of the tokens in the sequence. Positional encodings are added to the input embeddings at the bottoms of the encoder and decoder stacks."],
    ["5. Training", "We trained on the standard WMT 2014 English-German dataset consisting of about 4.5 million sentence pairs. Sentences were encoded using byte-pair encoding. We used the Adam optimizer with a warmup schedule and dropout during training."],
    ["6. Results", "On the WMT 2014 English-to-German translation task, the big Transformer model outperforms the best previously reported models, including ensembles, by more than 2.0 BLEU, establishing a new state-of-the-art BLEU score of 28.4."],
    ["7. Conclusion", "In this work, we presented the Transformer, the first sequence transduction model based entirely on attention, replacing the recurrent layers most commonly used in encoder-decoder architectures with multi-headed self-attention."],
  ];
  function attentionPage(page: number): Block[] {
    if (page === 1) {
      return [
        { kind: "title", text: "Attention Is All You Need", full: true },
        { kind: "subtitle", text: "Vaswani et al. · 2017 · arXiv:1706.03762", full: true },
        { kind: "para", text: "Abstract. The dominant sequence transduction models are based on complex recurrent or convolutional neural networks that include an encoder and a decoder. We propose a new simple network architecture, the Transformer, based solely on attention mechanisms, dispensing with recurrence and convolutions entirely.", full: true },
        { kind: "heading", text: "1. Introduction" },
        { kind: "para", text: "Recurrent neural networks, long short-term memory and gated recurrent neural networks in particular, have been firmly established as state of the art approaches in sequence modeling and transduction problems such as language modeling and machine translation. The Transformer allows modeling of dependencies without regard to their distance in the input or output sequences." },
        { kind: "figure", figure: "attention" },
        { kind: "para", text: "We show that the Transformer generalizes well to other tasks by applying it successfully to English constituency parsing both with large and limited training data. The architecture is parallelizable and requires significantly less training time." },
        { kind: "para", text: "The encoder and decoder are composed of stacked self-attention and point-wise, fully connected layers. Residual connections and layer normalization surround each sub-layer, and positional encodings inject sequence order." },
      ];
    }
    const [title, text] = attentionSections[(page - 2) % attentionSections.length];
    const filler = [
      "The attention mechanism computes a weighted sum of values, where weights come from the compatibility between queries and keys. Scaled dot-product attention divides the dot products by the square root of the key dimension to keep gradients stable.",
      "Multi-head attention projects queries, keys and values into multiple subspaces so the model can jointly attend to information from different representation subspaces at different positions.",
      "Positional encodings use sine and cosine functions of different frequencies, allowing the model to extrapolate to sequence lengths longer than those encountered during training.",
      "Residual connections around each sub-layer make optimization easier, while layer normalization stabilizes activations across deep stacks of self-attention and feed-forward blocks.",
      "The decoder uses masked self-attention to prevent positions from attending to subsequent positions, preserving the autoregressive property during generation.",
    ];
    return [
      { kind: "heading", text: title },
      { kind: "para", text },
      { kind: "figure", figure: page % 3 === 0 ? "attention" : page % 3 === 1 ? "transformer" : "attention" },
      { kind: "para", text: filler[(page - 2) % filler.length] },
      { kind: "para", text: filler[(page - 1) % filler.length] },
      { kind: "para", text: filler[(page + 1) % filler.length] },
      { kind: "para", text: "Experiments on machine translation and constituency parsing show that attention alone is sufficient to achieve state-of-the-art results while enabling substantially more parallel computation than recurrent models." },
      { kind: "para", text: "All sub-layers in the model produce outputs of dimension d-model equal to 512, and the inner-layer of the position-wise feed-forward network has dimension 2048. Dropout is applied to the output of each sub-layer before it is added to the sub-layer input and normalized." },
    ];
  }
  function backpropPage(): Block[] {
    return [
      { kind: "title", text: "Calculus on Computational Graphs: Backpropagation", full: true },
      { kind: "subtitle", text: "Christopher Olah · colah's blog · 2015", full: true },
      { kind: "heading", text: "Introduction" },
      { kind: "para", text: "Backpropagation is a common method for training artificial neural networks. It is a way of computing the gradient of a function with respect to its inputs by walking the computational graph backwards and applying the chain rule at each node." },
      { kind: "figure", figure: "backprop" },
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
  function genericPage(id: string, page: number): Block[] {
    const doc = getDoc(id);
    const title = doc?.title ?? "Imported document";
    return [
      { kind: "title", text: title, full: true },
      { kind: "subtitle", text: `Page ${page} · Local web demo facsimile`, full: true },
      { kind: "heading", text: "Overview" },
      { kind: "para", text: "This imported document is available for direct reading in the interactive web demo. Its pages are rendered locally with crisp vector text and a selectable word layer, without any network or AI requests." },
      { kind: "para", text: "Use the Pages panel for the Okular-style overview, pin pages for comparison, or turn on Instant Draw to annotate the page with ink." },
      { kind: "para", text: "Read Directly makes zero AI calls and spends zero AI credits. The demo mirrors that contract in the browser by keeping all reading state in local storage." },
    ];
  }
  function contentFor(id: string, page: number): Block[] {
    if (extraContent.has(id)) {
      const blocks = extraContent.get(id)!;
      return blocks.length ? blocks : genericPage(id, page);
    }
    if (id === "doc-bitcoin") return bitcoinPage(page);
    if (id === "doc-attention") return attentionPage(page);
    if (id === "doc-backprop") return backpropPage();
    return genericPage(id, page);
  }

  function wordWidth(text: string, size: number): number {
    return Math.max(2.5, text.length * size * 0.54);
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
    const push = (text: string, x: number, y: number, width: number, size: number, bold: boolean, serif: boolean, color = "#14151A") => {
      words.push({ text, rect: [x / PAGE_W, y / PAGE_H, width / PAGE_W, (size * 1.28) / PAGE_H], size, bold, serif, color });
    };
    const addWrapped = (text: string, x: number, y: number, maxW: number, size: number, lineH: number, bold: boolean, serif: boolean, color: string, center: boolean): number => {
      const tokens = text.split(/\s+/).filter(Boolean);
      if (!tokens.length) return y;
      if (center) {
        const totalW = tokens.reduce((sum, token) => sum + wordWidth(token, size), 0) + Math.max(0, tokens.length - 1) * size * 0.28;
        let cx = x + Math.max(0, (maxW - totalW) / 2);
        for (const token of tokens) {
          const width = wordWidth(token, size);
          push(token, cx, y, width, size, bold, serif, color);
          cx += width + size * 0.28;
        }
        return y + lineH;
      }
      let cx = x;
      let cy = y;
      for (const token of tokens) {
        const width = wordWidth(token, size);
        if (cx + width > x + maxW && cx > x) {
          cx = x;
          cy += lineH;
        }
        push(token, cx, cy, width, size, bold, serif, color);
        cx += width + size * 0.28;
      }
      return cy + lineH;
    };

    addWrapped(`GraceRead archival facsimile · ${title.slice(0, 52)}`, MARGIN_X, 32, PAGE_W - MARGIN_X * 2 - 80, 8.5, 11, false, false, "#475166", false);
    addWrapped(`Page ${page}`, PAGE_W - MARGIN_X - 44, 32, 44, 8.5, 11, false, false, "#475166", false);
    addWrapped(`Source: ${doc?.origin ?? "Local document"}`, MARGIN_X, PAGE_H - 34, PAGE_W - MARGIN_X * 2 - 90, 8, 10, false, false, "#475166", false);
    addWrapped(`Page ${page} of ${total}`, PAGE_W - MARGIN_X - 80, PAGE_H - 34, 80, 8, 10, false, false, "#475166", false);

    const blocks = contentFor(id, page);
    let fullY = 62;
    const flow: Block[] = [];
    for (const block of blocks) {
      if (block.kind === "figure") {
        flow.push(block);
        continue;
      }
      if (block.full) {
        if (block.kind === "title") {
          fullY = addWrapped(block.text, MARGIN_X, fullY, PAGE_W - MARGIN_X * 2, 22, 27, true, false, "#14151A", true) + 8;
        } else if (block.kind === "subtitle") {
          fullY = addWrapped(block.text, MARGIN_X, fullY, PAGE_W - MARGIN_X * 2, 10.5, 14, false, false, "#475166", true) + 12;
        } else if (block.kind === "heading") {
          fullY = addWrapped(block.text, MARGIN_X, fullY, PAGE_W - MARGIN_X * 2, 14, 18, true, false, "#14151A", false) + 4;
        } else if (block.kind === "para") {
          fullY = addWrapped(block.text, MARGIN_X, fullY, PAGE_W - MARGIN_X * 2, 11.2, 15, false, true, "#14151A", false) + 8;
        } else if (block.kind === "equation") {
          fullY = addWrapped(block.text, MARGIN_X, fullY, PAGE_W - MARGIN_X * 2, 12.5, 18, false, true, "#14151A", true) + 8;
        }
      } else {
        flow.push(block);
      }
    }
    let col = 0;
    const colX = (index: number) => MARGIN_X + index * (COL_W + COL_GAP);
    const maxY = PAGE_H - 58;
    const y = [fullY + 6, fullY + 6];
    const ensureSpace = (height: number): boolean => {
      if (y[col] + height <= maxY) return true;
      if (col === 0) {
        col = 1;
        return y[col] + height <= maxY;
      }
      return false;
    };
    for (const block of flow) {
      if (block.kind === "heading") {
        if (!ensureSpace(34)) continue;
        y[col] = addWrapped(block.text, colX(col), y[col], COL_W, 13.5, 18, true, false, "#14151A", false) + 6;
      } else if (block.kind === "para") {
        const estimatedLines = Math.max(1, Math.ceil((block.text.length * 11.2 * 0.54) / COL_W));
        if (!ensureSpace(estimatedLines * 15 + 10)) continue;
        y[col] = addWrapped(block.text, colX(col), y[col], COL_W, 11.2, 15, false, true, "#14151A", false) + 5;
      } else if (block.kind === "equation") {
        if (!ensureSpace(32)) continue;
        y[col] = addWrapped(block.text, colX(col), y[col], COL_W, 12.5, 18, false, true, "#14151A", true) + 8;
      } else if (block.kind === "figure") {
        const height = 154;
        if (!ensureSpace(height)) continue;
        figures.push({ kind: block.figure, x: colX(col) + 4, y: y[col] + 4, w: COL_W - 8, h: height - 8 });
        y[col] += height;
      }
    }
    const layout = { words, figures };
    layouts.set(key, layout);
    return layout;
  }

  function drawBox(ctx: CanvasRenderingContext2D, x: number, y: number, width: number, height: number, label: string) {
    ctx.fillStyle = "#FAF8F3";
    ctx.strokeStyle = "#14151A";
    ctx.lineWidth = 1.1;
    ctx.fillRect(x, y, width, height);
    ctx.strokeRect(x, y, width, height);
    ctx.fillStyle = "#14151A";
    ctx.font = "600 11px Helvetica Neue, Arial, sans-serif";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(label, x + width / 2, y + height / 2);
  }
  function drawArrow(ctx: CanvasRenderingContext2D, x1: number, y1: number, x2: number, y2: number) {
    ctx.strokeStyle = "#A43724";
    ctx.fillStyle = "#A43724";
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
    ctx.stroke();
    const angle = Math.atan2(y2 - y1, x2 - x1);
    ctx.beginPath();
    ctx.moveTo(x2, y2);
    ctx.lineTo(x2 - 8 * Math.cos(angle - 0.45), y2 - 8 * Math.sin(angle - 0.45));
    ctx.lineTo(x2 - 8 * Math.cos(angle + 0.45), y2 - 8 * Math.sin(angle + 0.45));
    ctx.closePath();
    ctx.fill();
  }
  function drawFigure(ctx: CanvasRenderingContext2D, fig: Figure, scale: number) {
    ctx.save();
    ctx.scale(scale, scale);
    const { x, y, w, h } = fig;
    ctx.fillStyle = "#FAF8F3";
    ctx.strokeStyle = "rgba(20,21,26,0.22)";
    ctx.lineWidth = 1;
    ctx.fillRect(x, y, w, h);
    ctx.strokeRect(x, y, w, h);
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    if (fig.kind === "chain" || fig.kind === "txchain") {
      const count = 4;
      const gap = 18;
      const bw = (w - 28 - gap * (count - 1)) / count;
      const bh = 54;
      const by = y + (h - bh) / 2;
      for (let i = 0; i < count; i++) {
        const bx = x + 14 + i * (bw + gap);
        drawBox(ctx, bx, by, bw, bh, i === 0 ? "Tx0" : `Tx${i}`);
        if (i > 0) drawArrow(ctx, bx - gap + 2, by + bh / 2, bx - 2, by + bh / 2);
      }
      ctx.fillStyle = "#475166";
      ctx.font = "10px Helvetica Neue, Arial, sans-serif";
      ctx.fillText("Each owner signs a hash of the previous transaction", x + w / 2, y + h - 12);
    } else if (fig.kind === "timestamp") {
      const bw = (w - 36) / 3;
      const bh = 56;
      const by = y + 26;
      for (let i = 0; i < 3; i++) {
        const bx = x + 12 + i * (bw + 6);
        drawBox(ctx, bx, by, bw, bh, `Block ${i}`);
        if (i > 0) drawArrow(ctx, bx - 4, by + bh / 2, bx - 1, by + bh / 2);
      }
      ctx.fillStyle = "#475166";
      ctx.font = "10px Helvetica Neue, Arial, sans-serif";
      ctx.fillText("Hash chain · each timestamp includes the previous hash", x + w / 2, y + h - 14);
    } else if (fig.kind === "pow") {
      drawBox(ctx, x + 18, y + 34, w * 0.34, 52, "Block header + nonce");
      drawBox(ctx, x + w * 0.62, y + 34, w * 0.3, 52, "SHA-256");
      drawArrow(ctx, x + 18 + w * 0.34 + 4, y + 60, x + w * 0.62 - 4, y + 60);
      ctx.fillStyle = "#475166";
      ctx.font = "10px Helvetica Neue, Arial, sans-serif";
      ctx.fillText("Hash begins with required zero bits", x + w / 2, y + h - 16);
    } else if (fig.kind === "network") {
      const cx = x + w / 2;
      const cy = y + h / 2;
      const nodes = [[cx - 90, cy], [cx, cy - 36], [cx + 90, cy], [cx, cy + 36]];
      nodes.forEach(([nx, ny], index) => {
        ctx.beginPath();
        ctx.arc(nx, ny, 17, 0, Math.PI * 2);
        ctx.fillStyle = "#FFFEFC";
        ctx.fill();
        ctx.strokeStyle = "#14151A";
        ctx.stroke();
        ctx.fillStyle = "#14151A";
        ctx.font = "600 9px Helvetica Neue, Arial, sans-serif";
        ctx.fillText(`N${index + 1}`, nx, ny);
      });
      drawArrow(ctx, cx - 90 + 18, cy, cx - 2, cy);
      drawArrow(ctx, cx + 2, cy, cx + 90 - 18, cy);
      drawArrow(ctx, cx, cy - 18, cx, cy - 36 + 18);
      drawArrow(ctx, cx, cy + 36 - 18, cx, cy + 18);
      ctx.fillStyle = "#475166";
      ctx.font = "10px Helvetica Neue, Arial, sans-serif";
      ctx.fillText("Broadcast · collect · prove work · accept longest chain", x + w / 2, y + h - 12);
    } else if (fig.kind === "reward") {
      drawBox(ctx, x + 16, y + 34, w * 0.36, 54, "Block reward");
      drawBox(ctx, x + w * 0.64, y + 34, w * 0.28, 54, "Fees");
      drawBox(ctx, x + w * 0.36, y + h - 46, w * 0.28, 34, "Miner");
      drawArrow(ctx, x + 16 + w * 0.36 + 3, y + 61, x + w * 0.36 - 3, y + h - 46 - 3);
      drawArrow(ctx, x + w * 0.64 - 3, y + 61, x + w * 0.36 + w * 0.28 + 3, y + h - 46 - 3);
    } else if (fig.kind === "merkle") {
      const cx = x + w / 2;
      drawBox(ctx, cx - 58, y + 14, 116, 32, "Block header · root");
      const childY = y + 66;
      const leafY = y + 112;
      const xs = [cx - 96, cx - 32, cx + 32, cx + 96];
      const mid = [cx - 64, cx + 64];
      mid.forEach((mx, i) => {
        drawBox(ctx, mx - 38, childY, 76, 26, `H${i}`);
        ctx.strokeStyle = "#14151A";
        ctx.beginPath();
        ctx.moveTo(mx, childY);
        ctx.lineTo(cx, y + 46);
        ctx.stroke();
      });
      xs.forEach((lx, i) => {
        drawBox(ctx, lx - 28, leafY, 56, 22, `Tx${i + 1}`);
        ctx.strokeStyle = "#14151A";
        ctx.beginPath();
        ctx.moveTo(lx, leafY);
        ctx.lineTo(mid[i < 2 ? 0 : 1], childY + 26);
        ctx.stroke();
      });
      ctx.fillStyle = "#475166";
      ctx.font = "10px Helvetica Neue, Arial, sans-serif";
      ctx.fillText("Merkle tree · pruned branches keep the root", x + w / 2, y + h - 8);
    } else if (fig.kind === "attention" || fig.kind === "transformer") {
      const bw = (w - 36) / 3;
      const labels = fig.kind === "attention" ? ["Query", "Key", "Value"] : ["Encoder", "Decoder", "Output"];
      for (let i = 0; i < 3; i++) {
        drawBox(ctx, x + 12 + i * (bw + 6), y + 30, bw, 44, labels[i]);
        if (i < 2) drawArrow(ctx, x + 12 + i * (bw + 6) + bw, y + 52, x + 12 + (i + 1) * (bw + 6) - 2, y + 52);
      }
      drawBox(ctx, x + w * 0.22, y + h - 54, w * 0.56, 34, fig.kind === "attention" ? "Scaled dot-product attention" : "Multi-head attention");
      drawArrow(ctx, x + w / 2, y + 76, x + w / 2, y + h - 54);
      ctx.fillStyle = "#475166";
      ctx.font = "10px Helvetica Neue, Arial, sans-serif";
      ctx.fillText("Attention is all you need", x + w / 2, y + 14);
    } else if (fig.kind === "backprop") {
      const cy = y + h / 2;
      const xs = [x + 36, x + w * 0.38, x + w * 0.62, x + w - 42];
      const labels = ["x", "f(x)", "g(f)", "Loss"];
      xs.forEach((nx, i) => drawBox(ctx, nx - 24, cy - 20, 48, 40, labels[i]));
      for (let i = 0; i < xs.length - 1; i++) {
        drawArrow(ctx, xs[i] + 25, cy - 8, xs[i + 1] - 26, cy - 8);
        ctx.strokeStyle = "#A43724";
        ctx.setLineDash([4, 3]);
        drawArrow(ctx, xs[i + 1] - 26, cy + 10, xs[i] + 25, cy + 10);
        ctx.setLineDash([]);
      }
      ctx.fillStyle = "#475166";
      ctx.font = "10px Helvetica Neue, Arial, sans-serif";
      ctx.fillText("Forward values →   ← backward gradients", x + w / 2, y + h - 10);
    } else {
      drawBox(ctx, x + w * 0.25, y + h * 0.3, w * 0.5, 42, "Diagram");
    }
    ctx.restore();
  }

  function pageCanvas(id: string, page: number, width: number): HTMLCanvasElement {
    const layout = layoutPage(id, page);
    const height = Math.round(width * PAGE_H / PAGE_W);
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("Canvas unavailable");
    const scale = width / PAGE_W;
    ctx.fillStyle = "#FFFEFC";
    ctx.fillRect(0, 0, width, height);
    ctx.strokeStyle = "rgba(20,21,26,0.12)";
    ctx.lineWidth = 1;
    ctx.strokeRect(0.5, 0.5, width - 1, height - 1);
    for (const figure of layout.figures) drawFigure(ctx, figure, scale);
    for (const word of layout.words) {
      ctx.font = `${word.bold ? "600" : "400"} ${Math.max(6, word.size * scale)}px ${word.serif ? 'Georgia, "Times New Roman", serif' : '"Helvetica Neue", Arial, sans-serif'}`;
      ctx.fillStyle = word.color;
      ctx.textAlign = "left";
      ctx.textBaseline = "alphabetic";
      const x = word.rect[0] * width;
      const top = word.rect[1] * height;
      const h = word.rect[3] * height;
      ctx.fillText(word.text, x, top + h * 0.78);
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
    const width = Math.max(120, Math.round(PAGE_W * factor));
    const key = `${id}:${page}:${width}`;
    const cached = pageBuffers.get(key);
    if (cached) return cached.slice(0);
    const buffer = canvasToBuffer(pageCanvas(id, page, width));
    pageBuffers.set(key, buffer);
    return buffer.slice(0);
  }
  function renderThumbnail(id: string): AnyRecord | null {
    const cached = thumbnailCache.get(id);
    if (cached) return cached;
    if (!getDoc(id)) return null;
    const canvas = pageCanvas(id, 1, 420);
    const thumbnail = { dataUrl: canvas.toDataURL("image/png"), width: canvas.width, height: canvas.height };
    thumbnailCache.set(id, thumbnail);
    return thumbnail;
  }

  function evidenceFor(page: number, phrase: string): AnyRecord {
    const words = layoutPage("doc-bitcoin", page).words;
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
    if (start < 0) start = 0;
    const end = Math.min(words.length, start + Math.max(1, target.length));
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
          documentId: "doc-bitcoin",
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
      id: "kept-bitcoin-pow-1",
      kind: "explanation",
      title: "Proof-of-Work & Longest Chain",
      body: "Proof-of-work scans for a nonce whose SHA-256 hash begins with zero bits. The longest chain carries the greatest accumulated work, so honest nodes outpace attackers.",
      provenance: {
        document_id: "doc-bitcoin",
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
      jobs: [],
      keyConnected: false,
      composed: {},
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
      // Fall back to a fresh local demo state.
    }
    return defaultState();
  }
  function saveState() {
    try {
      localStorage.setItem(STORE_KEY, JSON.stringify(state));
    } catch {
      // Private browsing may reject localStorage; the session still works.
    }
  }
  const state: SavedState = loadState();

  resetDemoStores = () => {
    extraDocs.length = 0;
    extraContent.clear();
    layouts.clear();
    pageBuffers.clear();
    thumbnailCache.clear();
    progressMap.clear();
    grants.clear();
    bitcoinEditionCache = undefined;
    const fresh = defaultState();
    state.positions = fresh.positions;
    state.notes = fresh.notes;
    state.noteSeq = fresh.noteSeq;
    state.editionStates = fresh.editionStates;
    state.keptItems = fresh.keptItems;
    state.scene = fresh.scene;
    state.jobs = fresh.jobs;
    state.keyConnected = fresh.keyConnected;
    state.composed = fresh.composed;
    voiceState = {
      state: "idle",
      cursor: null,
      mic_amplitude: 0,
      capture_active: false,
      active_spoken_beat_id: null,
      playback_position: null,
      interrupted: null,
      partial_transcript: null,
      turns: [],
    };
    silentWav = "";
    nextGrant = 1;
    nextJob = 1;
  };

  function scopeFor(request: AnyRecord): AnyRecord {
    if (request.kind === "composeChapter") {
      const doc = getDoc(request.documentId);
      const chapter = doc?.eligibility?.chapters?.[request.chapterIndex] ?? { first_page: 1, page_count: doc?.pageCount ?? 1 };
      return {
        kind: "composeChapter",
        intention: request.intention ?? null,
        documentId: request.documentId,
        chapterIndex: request.chapterIndex,
        firstPage: chapter.first_page,
        pageCount: chapter.page_count,
      };
    }
    return { ...request };
  }
  function updateJob(id: string, patch: AnyRecord): AnyRecord | undefined {
    const job = state.jobs.find((item) => item.id === id);
    if (!job) return undefined;
    Object.assign(job, patch);
    job.version = (job.version ?? 0) + 1;
    saveState();
    emitEvent("job_changed", job);
    return job;
  }
  function startJobSimulation(job: AnyRecord) {
    const scope = job.scope;
    const active = () => {
      const current = state.jobs.find((item) => item.id === job.id);
      return !!current && current.state !== "cancelled" && current.state !== "completed";
    };
    if (scope.kind === "composeFull" || scope.kind === "composeChapter") {
      const blueprint = bitcoinEdition().blueprint;
      const passes = ["structure", "dependencies", "evidence", "visuals", "narrative", "verification"];
      window.setTimeout(() => {
        if (active()) updateJob(job.id, { state: "sending", externalActive: true });
      }, 180);
      window.setTimeout(() => {
        if (active()) updateJob(job.id, { state: "submitted", externalActive: true });
      }, 380);
      window.setTimeout(() => {
        if (active()) updateJob(job.id, { state: "fetching", externalActive: true });
      }, 560);
      passes.forEach((pass, index) => {
        window.setTimeout(() => {
          if (!active()) return;
          const progress = {
            jobId: job.id,
            version: index + 1,
            pass,
            nodes: blueprint.nodes,
            edges: index >= 1 ? blueprint.edges : [],
            verified: pass === "verification",
          };
          progressMap.set(job.id, progress);
          emitEvent("composition_progress", progress);
        }, 700 + index * 190);
      });
      window.setTimeout(() => {
        if (!active()) return;
        progressMap.set(job.id, {
          jobId: job.id,
          version: passes.length,
          pass: "verification",
          nodes: blueprint.nodes,
          edges: blueprint.edges,
          verified: true,
        });
        state.composed[scope.documentId] = true;
        updateJob(job.id, { state: "completed", externalActive: false });
        saveState();
        if (scope.documentId === "doc-bitcoin") {
          window.setTimeout(() => {
            if (document.querySelector(".publication, .reader")) return;
            const plate = document.querySelector<HTMLButtonElement>('.plate[data-id="doc-bitcoin"]');
            if (plate && !plate.disabled) plate.click();
          }, 650);
        }
      }, 1900);
      return;
    }
    window.setTimeout(() => {
      if (active()) updateJob(job.id, { state: "completed", externalActive: false });
    }, 700);
  }

  function makeSilentWavBase64(): string {
    if (silentWav) return silentWav;
    const sampleRate = 8000;
    const samples = 1200;
    const dataBytes = samples * 2;
    const buffer = new ArrayBuffer(44 + dataBytes);
    const view = new DataView(buffer);
    const writeString = (offset: number, value: string) => {
      for (let i = 0; i < value.length; i++) view.setUint8(offset + i, value.charCodeAt(i));
    };
    writeString(0, "RIFF");
    view.setUint32(4, 36 + dataBytes, true);
    writeString(8, "WAVE");
    writeString(12, "fmt ");
    view.setUint32(16, 16, true);
    view.setUint16(20, 1, true);
    view.setUint16(22, 1, true);
    view.setUint32(24, sampleRate, true);
    view.setUint32(28, sampleRate * 2, true);
    view.setUint16(32, 2, true);
    view.setUint16(34, 16, true);
    writeString(36, "data");
    view.setUint32(40, dataBytes, true);
    const bytes = new Uint8Array(buffer);
    let binary = "";
    for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i]);
    silentWav = btoa(binary);
    return silentWav;
  }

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

  async function handleInvoke(cmd: string, args: AnyRecord = {}, options?: AnyRecord): Promise<any> {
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
        return state.keyConnected;
      case "sarvam_connect":
        state.keyConnected = true;
        saveState();
        return true;
      case "sarvam_disconnect":
        state.keyConnected = false;
        saveState();
        return null;
      case "sarvam_test":
        return null;
      case "list_documents":
        return allDocs().map(sourceFor);
      case "import_pdf": {
        const header = options?.headers?.["x-source-name"];
        let name = "Imported document";
        try {
          if (typeof header === "string" && header) name = atob(header);
        } catch {
          // Keep the fallback name.
        }
        const id = `doc-import-${extraDocs.length + 1}`;
        const lower = name.toLowerCase();
        const format: DemoDoc["format"] = lower.endsWith(".md") || lower.endsWith(".markdown") ? "markdown" : lower.endsWith(".html") || lower.endsWith(".htm") ? "html" : "pdf";
        const doc: DemoDoc = {
          id,
          title: name.replace(/\.[^.]+$/, "") || "Imported document",
          format,
          origin: null,
          revision: null,
          eligibility: { triage: "full", chapters: [{ title: "Full document", first_page: 1, page_count: 1 }], observations: [] },
          pageCount: 1,
          page: 1,
          offset: 0,
        };
        extraDocs.push(doc);
        extraContent.set(id, genericPage(id, 1));
        return sourceFor(doc);
      }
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
        return args.documentId === "doc-bitcoin" ? [bitcoinEdition().summary] : [];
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
      case "get_composition_progress":
        return progressMap.get(args.jobId) ?? null;
      case "preview_action": {
        const scope = scopeFor(args.request ?? {});
        const grantId = `grant-${nextGrant++}`;
        grants.set(grantId, scope);
        return { grantId, scope, provider: "Sarvam", mayCost: true };
      }
      case "start_job": {
        const scope = grants.get(args.grantId);
        if (!scope) throw new Error("The action grant is missing or expired.");
        grants.delete(args.grantId);
        const job = {
          id: `job-${nextJob++}`,
          scope,
          state: "queued",
          version: 1,
          externalActive: false,
          errorCode: null,
        };
        state.jobs.unshift(job);
        saveState();
        emitEvent("job_changed", job);
        startJobSimulation(job);
        return job;
      }
      case "list_jobs":
        return state.jobs;
      case "cancel_job": {
        const job = updateJob(args.jobId, { state: "cancelled", externalActive: false });
        if (!job) throw new Error("The job was not found.");
        return job;
      }
      case "resume_job": {
        const job = state.jobs.find((item) => item.id === args.jobId);
        if (!job) throw new Error("The job was not found.");
        updateJob(job.id, { state: "completed", externalActive: false, errorCode: null });
        return job;
      }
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
      case "voice_synthesize_beat": {
        return { audioBase64: makeSilentWavBase64(), mimeType: "audio/wav", languageCode: String(args.languageCode ?? "en-IN") };
      }
      case "voice_get_state":
        return clone(voiceState);
      case "voice_start_narration":
        voiceState = {
          ...voiceState,
          state: "narrating",
          cursor: { edition_id: args.editionId, beat_id: args.beatId },
          active_spoken_beat_id: args.beatId,
          playback_position: { beat_id: args.beatId, segment: 0, offset_ms: 0 },
          capture_active: false,
        };
        return clone(voiceState);
      case "voice_barge_in": {
        const cursor = { edition_id: args.editionId, beat_id: args.beatId };
        voiceState = {
          ...voiceState,
          state: "listening",
          cursor,
          capture_active: true,
          mic_amplitude: 0.2,
          active_spoken_beat_id: args.beatId,
          interrupted: { cursor, position: { beat_id: args.beatId, segment: 0, offset_ms: 0 }, from_state: "narrating" },
        };
        return clone(voiceState);
      }
      case "voice_set_amplitude":
        voiceState.mic_amplitude = Number(args.level ?? 0);
        return clone(voiceState);
      case "voice_stop":
        voiceState = { ...voiceState, state: "idle", capture_active: false, mic_amplitude: 0, active_spoken_beat_id: null, playback_position: null };
        return clone(voiceState);
      case "check_for_updates":
        return {
          currentVersion: "1.0.0",
          latestVersion: null,
          updateAvailable: false,
          releaseUrl: "https://github.com/plicanop/graceread/releases",
          status: "unavailable",
        };
      case "start_voice":
      case "control_voice":
      case "translate":
      case "sarvam_chat":
      case "memory_links":
      case "extract_page":
        return null;
      default:
        return null;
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

  function injectPill() {
    const mount = () => {
      if (document.getElementById("graceread-web-demo-pill")) return;
      const pill = document.createElement("div");
      pill.id = "graceread-web-demo-pill";
      Object.assign(pill.style, {
        position: "fixed", left: "16px", bottom: "16px", zIndex: "2147483000",
        display: "flex", alignItems: "center", gap: "8px", padding: "8px 12px",
        borderRadius: "9999px", background: "rgba(255,254,252,0.86)",
        backdropFilter: "blur(18px)", border: "1px solid rgba(20,21,26,0.12)",
        boxShadow: "0 8px 24px -12px rgba(15,23,42,0.28)",
        font: "500 12px/1.3 system-ui, sans-serif", color: "#14151A",
      });
      const link = document.createElement("a");
      link.href = LATEST_RELEASE_FALLBACK_URL;
      link.target = "_blank";
      link.rel = "noreferrer";
      link.textContent = "Interactive Web Demo · Download Linux v1.0.0 AppImage ↗";
      link.style.color = "inherit";
      link.style.textDecoration = "none";
      void resolveLatestAppImageUrl().then((url) => {
        link.href = url;
      });
      const close = document.createElement("button");
      close.type = "button";
      close.textContent = "×";
      close.setAttribute("aria-label", "Dismiss demo notice");
      close.style.cssText = "border:0;background:transparent;cursor:pointer;font-size:16px;line-height:1;padding:0 2px;color:#475166";
      close.onclick = () => pill.remove();
      pill.append(link, close);
      document.body.append(pill);
    };
    if (document.body) mount();
    else window.addEventListener("DOMContentLoaded", mount, { once: true });
  }
  injectPill();
}
