package com.brushquestions.authpreview

import android.app.Activity
import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

@TauriPlugin
class CredentialStorePlugin(private val activity: Activity) : Plugin(activity) {
    private val alias = "brush.auth.session.v1"
    private val preferences get() = activity.getSharedPreferences("auth_session", Context.MODE_PRIVATE)

    private fun secret(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        if (store.containsAlias(alias)) return store.getKey(alias, null) as SecretKey
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .setRandomizedEncryptionRequired(true)
            .build())
        return generator.generateKey()
    }

    private fun readRecord(): String? {
        val encoded = preferences.getString("ciphertext", null) ?: return null
        val bytes = Base64.decode(encoded, Base64.NO_WRAP)
        require(bytes.size > 28)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, secret(), GCMParameterSpec(128, bytes.copyOfRange(0, 12)))
        return String(cipher.doFinal(bytes.copyOfRange(12, bytes.size)), Charsets.UTF_8)
    }

    @Command
    fun read(invoke: Invoke) {
        try { invoke.resolve(JSObject().put("value", readRecord())) }
        catch (_: Exception) { invoke.reject("SECURE_STORAGE") }
    }

    @Command
    fun write(invoke: Invoke) {
        try {
            val value = invoke.getArgs().getString("value") ?: throw IllegalArgumentException()
            require(value.length < 4096)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, secret())
            require(cipher.iv.size == 12)
            val encrypted = cipher.iv + cipher.doFinal(value.toByteArray(Charsets.UTF_8))
            check(preferences.edit().putString("ciphertext", Base64.encodeToString(encrypted, Base64.NO_WRAP)).commit())
            check(readRecord() == value)
            invoke.resolve(JSObject().put("value", null))
        } catch (_: Exception) { invoke.reject("SECURE_STORAGE") }
    }

    @Command
    fun clear(invoke: Invoke) {
        try {
            check(preferences.edit().clear().commit())
            check(!preferences.contains("ciphertext"))
            invoke.resolve(JSObject().put("value", null))
        } catch (_: Exception) { invoke.reject("SECURE_STORAGE") }
    }

    @Command
    fun finish(invoke: Invoke) {
        invoke.resolve(JSObject().put("value", null))
        activity.finish()
    }
}
