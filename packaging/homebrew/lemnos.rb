cask "lemnos" do
  version "{{VERSION}}"
  sha256 "{{DMG_SHA256}}"

  url "https://github.com/bastitva0-blip/lemnos/releases/download/v#{version}/Lemnos_#{version}_universal.dmg"
  name "Lemnos"
  desc "Menu bar app that watches coding agent sessions, approvals and costs"
  homepage "https://github.com/bastitva0-blip/lemnos"

  depends_on macos: ">= :sonoma"

  app "Lemnos.app"

  zap trash: [
    "~/Library/Application Support/dev.lemnos.app",
    "~/Library/Application Support/lemnos",
  ]

  caveats <<~EOS
    Lemnos #{version} is not code-signed. Open it once with right-click, then Open,
    or allow it in System Settings, Privacy & Security.
    Remove the approvals hook in Lemnos settings before uninstalling.
  EOS
end
