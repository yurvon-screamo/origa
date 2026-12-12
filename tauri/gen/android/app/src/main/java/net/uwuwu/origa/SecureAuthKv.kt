package net.uwuwu.origa

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import java.io.File
import java.io.FileOutputStream
import java.net.URLEncoder
import java.security.KeyStore
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Encrypted KV store for the auth session (uwuwu#1903): AES-256-GCM with a
 * non-exportable AndroidKeyStore key (`origa_auth_kv`), ciphertext files in
 * `noBackupFilesDir/authkv/` — outside Auto Backup and device transfer by
 * platform definition, so a restored backup carries no readable session.
 *
 * Failure channel: a ciphertext that cannot be authenticated (key lost or
 * invalidated while the file exists) throws [DecryptException], which the
 * Rust side maps to `AuthStoreError::Decrypt`. Other failures are plain
 * exceptions (-> Backend).
 */
object SecureAuthKv {
    class DecryptException(message: String, cause: Throwable? = null) :
        Exception(message, cause)

    private const val KEY_ALIAS = "origa_auth_kv"
    private const val IV_BYTES = 12
    private const val GCM_TAG_BITS = 128

    @Volatile
    private var appContext: Context? = null

    @JvmStatic
    fun init(context: Context) {
        appContext = context.applicationContext
    }

    private fun context(): Context =
        appContext ?: throw IllegalStateException("SecureAuthKv.init not called")

    private fun storageDir(): File {
        val dir = File(context().noBackupFilesDir, "authkv")
        dir.mkdirs()
        return dir
    }

    private fun fileFor(key: String): File =
        File(storageDir(), URLEncoder.encode(key, "UTF-8"))

    private fun secretKey(): SecretKey {
        val keyStore = KeyStore.getInstance("AndroidKeyStore")
        keyStore.load(null)
        (keyStore.getEntry(KEY_ALIAS, null) as? KeyStore.SecretKeyEntry)?.let {
            return it.secretKey
        }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        val spec = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        generator.init(spec)
        return generator.generateKey()
    }

    @JvmStatic
    fun get(key: String): String? {
        val file = fileFor(key)
        if (!file.exists()) {
            return null
        }
        val blob = file.readBytes()
        if (blob.size <= IV_BYTES) {
            throw DecryptException("SecureAuthKv record too short: $key")
        }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        try {
            cipher.init(Cipher.DECRYPT_MODE, secretKey(), GCMParameterSpec(GCM_TAG_BITS, blob, 0, IV_BYTES))
        } catch (e: KeyPermanentlyInvalidatedException) {
            throw DecryptException("SecureAuthKv key permanently invalidated", e)
        }
        try {
            val plain = cipher.doFinal(blob, IV_BYTES, blob.size - IV_BYTES)
            return String(plain, Charsets.UTF_8)
        } catch (e: AEADBadTagException) {
            throw DecryptException("SecureAuthKv authentication failed", e)
        }
    }

    @JvmStatic
    fun set(key: String, value: String) {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, secretKey())
        val cipherText = cipher.doFinal(value.toByteArray(Charsets.UTF_8))
        val blob = cipher.iv + cipherText
        val target = fileFor(key)
        val temp = File(target.parentFile, target.name + ".tmp")
        // fsync before the rename: a power loss after a bare rename
        // could otherwise leave a zero-length ciphertext behind,
        // which the next read would treat as undecryptable (uwuwu#1903).
        FileOutputStream(temp).use { out ->
            out.write(blob)
            out.flush()
            out.fd.sync()
        }
        if (!temp.renameTo(target)) {
            temp.copyTo(target, overwrite = true)
            temp.delete()
        }
    }

    @JvmStatic
    fun delete(key: String) {
        val file = fileFor(key)
        if (file.exists() && !file.delete()) {
            throw IllegalStateException("SecureAuthKv delete failed: $key")
        }
    }
}
