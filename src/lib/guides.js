// How to get a key, told to somebody who has never seen one.
export const GUIDES = {
  tmdb: {
    name: "TMDB",
    site: "themoviedb.org",
    why: "Brings posters, backdrops, cast, summaries and episode names. It is free.",
    steps: [
      "Create a free account at themoviedb.org and confirm your e-mail.",
      "Open Settings, then API, and ask for a key for personal use. The form wants a short description; “My own film library” will do.",
      "Copy the API Key or the longer API Read Access Token. Both work here.",
      "Paste it and press Save key. Binge tries it at once, so a typo shows right away.",
    ],
  },
  subdl: {
    name: "SubDL",
    site: "subdl.com",
    why: "Finds subtitles while you watch, with many in Persian.",
    steps: ["Create an account at subdl.com and sign in.", "Open your profile and find the API key.", "Copy it, paste it here and press Save key."],
  },
  opensubtitles: {
    name: "OpenSubtitles",
    site: "opensubtitles.com",
    why: "A second place to look for subtitles. It can recognise your exact file, so the timing fits. You do not need it if SubDL is enough for you.",
    steps: [
      "Create an account at opensubtitles.com (not .org) and sign in.",
      "Open API consumers in your profile and add a new consumer. Any name will do.",
      "Copy its API key, paste it here and press Save key.",
      "How many subtitles you may download each day depends on your account there.",
    ],
  },
};
