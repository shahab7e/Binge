package io.github.shahab7e.binge

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** The TMDB key and the passwords of servers, encrypted with a key that never leaves the TV's keystore. */
class Vault(context: Context) {
    private val saved = context.getSharedPreferences("vault", Context.MODE_PRIVATE)

    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(NAME, null) as? SecretKey)?.let { return it }
        val spec = KeyGenParameterSpec.Builder(NAME, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build()
        return KeyGenerator.getInstance("AES", "AndroidKeyStore").apply { init(spec) }.generateKey()
    }

    fun has(name: String) = saved.contains(name)

    @Synchronized fun read(name: String): String? = runCatching {
        val (iv, text) = (saved.getString(name, null) ?: return null).split(':').map { Base64.decode(it, Base64.NO_WRAP) }
        val cipher = Cipher.getInstance(KIND).apply { init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, iv)) }
        String(cipher.doFinal(text))
    }.getOrNull()

    /** Stores `value`, or removes the entry when it is empty. */
    @Synchronized fun write(name: String, value: String) {
        if (value.isEmpty()) return saved.edit().remove(name).apply()
        val cipher = Cipher.getInstance(KIND).apply { init(Cipher.ENCRYPT_MODE, key()) }
        val parts = listOf(cipher.iv, cipher.doFinal(value.toByteArray())).joinToString(":") { Base64.encodeToString(it, Base64.NO_WRAP) }
        saved.edit().putString(name, parts).apply()
    }

    private companion object {
        const val NAME = "binge"
        const val KIND = "AES/GCM/NoPadding"
    }
}
