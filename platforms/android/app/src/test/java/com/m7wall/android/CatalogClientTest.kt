package com.m7wall.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CatalogClientTest {

    @Test
    fun validatesUrlsAndRejectsUntrusted() {
        val okDownload =
            "https://github.com/aamir-dev7/M7Wall-Wallpapers/releases/download/pack-01/neon.mp4"
        assertTrue(CatalogClient.isValidDownloadUrl(okDownload))
        assertFalse(CatalogClient.isValidDownloadUrl("http://github.com/aamir-dev7/M7Wall-Wallpapers/releases/download/pack-01/neon.mp4"))
        assertFalse(CatalogClient.isValidDownloadUrl("https://evil.example.com/aamir-dev7/M7Wall-Wallpapers/releases/download/pack-01/neon.mp4"))
        assertFalse(CatalogClient.isValidDownloadUrl("https://github.com/other/repo/releases/download/pack-01/neon.mp4"))
        assertFalse(CatalogClient.isValidDownloadUrl("https://github.com/aamir-dev7/M7Wall-Wallpapers/releases/download/pack-01/../neon.mp4"))

        assertTrue(CatalogClient.isValidThumbUrl(""))
        assertTrue(CatalogClient.isValidThumbUrl("https://raw.githubusercontent.com/aamir-dev7/M7Wall-Wallpapers/main/thumb.jpg"))
        assertFalse(CatalogClient.isValidThumbUrl("https://evil.example.com/aamir-dev7/M7Wall-Wallpapers/thumb.jpg"))
    }

    @Test
    fun parsesRunQueryAndFiltersMobile() {
        val sha = "a".repeat(64)
        val raw = """
            [
              {
                "document": {
                  "name": "projects/p/databases/d/documents/catalog/item_mobile",
                  "fields": {
                    "title": {"stringValue": "Neon Pulse"},
                    "kind": {"stringValue": "video"},
                    "platform": {"stringValue": "mobile"},
                    "resolution": {"stringValue": "1080x1920"},
                    "size_bytes": {"integerValue": "2048"},
                    "sha256": {"stringValue": "$sha"},
                    "download_url": {"stringValue": "https://github.com/aamir-dev7/M7Wall-Wallpapers/releases/download/pack-01/neon.mp4"},
                    "thumb_url": {"stringValue": ""},
                    "featured": {"booleanValue": true},
                    "enabled": {"booleanValue": true}
                  }
                }
              },
              {
                "document": {
                  "name": "projects/p/databases/d/documents/catalog/item_desktop",
                  "fields": {
                    "title": {"stringValue": "Desktop Only"},
                    "kind": {"stringValue": "shader"},
                    "platform": {"stringValue": "desktop"},
                    "resolution": {"stringValue": "4K"},
                    "size_bytes": {"integerValue": "1024"},
                    "sha256": {"stringValue": "$sha"},
                    "download_url": {"stringValue": "https://github.com/aamir-dev7/M7Wall-Wallpapers/releases/download/pack-01/d.wgsl"},
                    "enabled": {"booleanValue": true}
                  }
                }
              },
              {
                "document": {
                  "name": "projects/p/databases/d/documents/catalog/item_disabled",
                  "fields": {
                    "title": {"stringValue": "Hidden"},
                    "kind": {"stringValue": "video"},
                    "platform": {"stringValue": "all"},
                    "size_bytes": {"integerValue": "1024"},
                    "sha256": {"stringValue": "$sha"},
                    "download_url": {"stringValue": "https://github.com/aamir-dev7/M7Wall-Wallpapers/releases/download/pack-01/h.mp4"},
                    "enabled": {"booleanValue": false}
                  }
                }
              }
            ]
        """.trimIndent()

        val items = CatalogClient.parseRunQueryResponse(raw)
        assertEquals(1, items.size)
        assertEquals("item_mobile", items[0].id)
        assertEquals("Neon Pulse", items[0].title)
        assertTrue(items[0].featured)
    }
}
