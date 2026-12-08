import GlassCore
import SwiftUI

// MARK: - Segmented Control (GlassDesign v0.15.4)

public struct GlassSegmentedOption<ID: Hashable>: Identifiable {
    public let id: ID
    public let label: String
    public let iconKey: String?

    public init(id: ID, label: String, icon: String? = nil) {
        self.id = id
        self.label = label
        self.iconKey = icon
    }
}

public struct GlassSegmented<ID: Hashable & Sendable>: View {
    @Environment(\.glassTheme) private var theme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Namespace private var pillNamespace

    private let options: [GlassSegmentedOption<ID>]
    @Binding private var selection: ID
    private let size: GlassControlSize

    public init(
        options: [GlassSegmentedOption<ID>],
        selection: Binding<ID>,
        size: GlassControlSize = .md
    ) {
        self.options = options
        self._selection = selection
        self.size = size
    }

    public var body: some View {
        let colors = theme.colors

        GlassEffectGroup(spacing: 2) {
            HStack(spacing: 2) {
                ForEach(options) { option in
                    let isSelected = (option.id == selection)
                    Button {
                        withAnimation(GlassMotion.quick(reduceMotion: reduceMotion)) {
                            selection = option.id
                        }
                    } label: {
                        HStack(spacing: GlassSpacing.s2) {
                            if let iconKey = option.iconKey {
                                GlassIcon(
                                    iconKey,
                                    size: size == .sm ? 12 : 13,
                                    color: isSelected ? colors.textPrimary : colors.textSecondary
                                )
                            }
                            if !option.label.isEmpty {
                                Text(option.label)
                                    .font(size == .sm ? GlassTypography.caption : GlassTypography.callout)
                                    .fontWeight(isSelected ? .medium : .regular)
                                    .foregroundStyle(isSelected ? colors.textPrimary : colors.textSecondary)
                            }
                        }
                        .padding(.horizontal, option.label.isEmpty ? GlassSpacing.s3 : GlassSpacing.s5)
                        .frame(height: size.height - 4)
                        .background {
                            if isSelected {
                                Capsule()
                                    .fill(colors.surfaceControlSolid)
                                    .glassMorphID(option.id, in: pillNamespace)
                                    .shadow(color: Color.black.opacity(colors.isDark ? 0.25 : 0.08), radius: 2, y: 1)
                            }
                        }
                        .contentShape(Capsule())
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(isSelected ? .isSelected : [])
                }
            }
            .padding(2)
            .background(colors.surfaceWell, in: Capsule())
            .overlay(Capsule().strokeBorder(colors.lineSoft, lineWidth: 1))
        }
    }
}
