// Sarvam Saaras v4 realtime uses or-IN for Odia. Bulbul uses od-IN.
export const inputLanguages: Record<string, string> = {
  auto: "Detect automatically",
  "en-IN": "English",
  "hi-IN": "Hindi",
  "gu-IN": "Gujarati",
  "bn-IN": "Bengali",
  "ta-IN": "Tamil",
  "te-IN": "Telugu",
  "mr-IN": "Marathi",
  "kn-IN": "Kannada",
  "ml-IN": "Malayalam",
  "pa-IN": "Punjabi",
  "or-IN": "Odia",
  "as-IN": "Assamese",
  "brx-IN": "Bodo",
  "doi-IN": "Dogri",
  "ks-IN": "Kashmiri",
  "kok-IN": "Konkani",
  "mai-IN": "Maithili",
  "mni-IN": "Manipuri",
  "ne-IN": "Nepali",
  "sa-IN": "Sanskrit",
  "sat-IN": "Santali",
  "sd-IN": "Sindhi",
  "ur-IN": "Urdu",
};

// Curated narration and conversation voices from
// https://docs.sarvam.ai/api/api-guides-tutorials/text-to-speech/voices
export const speakers: Record<string, Record<string, string>> = {
  "en-IN": {
    shubh_en_narration_gentle: "Shubh · Gentle",
    simran_en_narration: "Simran · Narration",
    aparna_en_companion: "Aparna · Companion",
    sarang_en_narration: "Sarang · Narration",
    shubh_enhi_ads: "Shubh · Hindi and English",
  },
  "hi-IN": {
    roopa_hi_narration: "Roopa · Narration",
    anand_hi_documentary: "Anand · Documentary",
    shilpa_hi_narration: "Shilpa · Narration",
    simran_enhi_customer: "Simran · Hindi and English",
  },
  "gu-IN": {
    pooja_gu_conversational: "Pooja",
    bhavik_gu_conversation: "Bhavik",
  },
  "bn-IN": { roopa_bn_conversational: "Roopa", arnab_bn_conversation: "Arnab" },
  "ta-IN": { gokul_ta_narration: "Gokul", meenakshi_ta_narration: "Meenakshi" },
  "te-IN": { kavitha_te_narration: "Kavitha", tarun_te_narration: "Tarun" },
  "mr-IN": { neha_mr_narration: "Neha", soham_mr_narration: "Soham" },
  "kn-IN": { chaitra_kn_narration: "Chaitra", prajwal_kn_narration: "Prajwal" },
  "ml-IN": { anagha_ml_companion: "Anagha", midhun_ml_companion: "Midhun" },
  "pa-IN": {
    harpreet_pa_narration: "Harpreet",
    anand_pa_conversation: "Anand",
  },
  "od-IN": { debasish_or_narration: "Debasish", barsha_or_stories: "Barsha" },
};

export const outputLanguages = Object.fromEntries(
  Object.keys(speakers).map((code) => [
    code,
    inputLanguages[code === "od-IN" ? "or-IN" : code],
  ]),
);

export function selectedVoice(language: string, speaker?: string) {
  const choices = speakers[language];
  return speaker && typeof choices[speaker] === "string"
    ? speaker
    : Object.keys(choices)[0];
}
