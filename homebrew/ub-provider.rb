class UbProvider < Formula
  desc "UB Network Provider — Share CPU, GPU, and storage to earn UBR tokens"
  homepage "https://unblockresearch.com"
  version "0.1.0"

  # For local development, install from source
  # In production, this would point to a GitHub release tarball
  url "https://github.com/unblock-research/ub-depin/archive/refs/tags/v0.1.0.tar.gz"
  sha256 "placeholder"

  depends_on "rust" => :build

  def install
    system "cargo", "build", "--release", "-p", "ub-provider"
    bin.install "target/release/ub-provider"

    # Install shell completions
    generate_completions_from_executable(bin/"ub-provider", "--generate-completions")
  end

  def caveats
    <<~EOS
      To get started:

      1. Open the UB Personal dApp and go to Settings → API Keys
      2. Generate a new API key
      3. Authenticate:
         ub-provider auth login --did <your-did> --api-key <your-key>
      4. Start sharing:
         ub-provider start

      Your machine will contribute resources and earn UBR tokens.

      Chain RPC defaults to http://localhost:9000
      Override with: ub-provider --chain-rpc <url> start
    EOS
  end

  test do
    assert_match "UB Network Provider", shell_output("#{bin}/ub-provider --help")
  end
end
