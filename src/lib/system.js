// What differs between the systems Binge runs on.
export const windows = navigator.userAgent.includes("Windows");

/** Where the user's keys are kept. */
export const VAULT = windows ? "Windows Credential Manager" : "the keyring of your desktop";
/** How a folder on the network looks. */
export const SHARE = windows ? "\\\\server\\films" : "/mnt/films";
/** Addresses of the pictures the app serves. WebView2 allows no scheme of our own. */
export const ART = windows ? "http://art.localhost/" : "art://localhost/";
